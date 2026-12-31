//! Barid spike, Windows side.
//!
//! Advertises `_barid._tcp` over mDNS on the fixed discovery port 47823, with the
//! transfer listener port carried in a TXT record. It accepts one TCP connection,
//! receives one file, verifies it, reports the hash back to the sender, then sends
//! one file back over the same connection.
//!
//! The wire format is written down in ../PROTOCOL-SPIKE.md and this file is the
//! reference implementation of it. This build is unauthenticated: it proves the
//! transport works, not that it is safe.

use std::collections::HashMap;
use std::env;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use mdns_sd::{ServiceDaemon, ServiceInfo};
use socket2::{Domain, Protocol, Socket, Type};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// Fixed frame header: 16 + 4 + 4 + 4 + 32 = 60 bytes.
const HEADER_LEN: usize = 60;
/// Payload size of every data frame except the last one of a file.
const CHUNK_SIZE: usize = 512 * 1024;
/// The fixed discovery port from DECISIONS.md. The transfer port varies and is
/// advertised in the TXT record instead.
const DISCOVERY_PORT: u16 = 47823;
const SERVICE_TYPE: &str = "_barid._tcp.local.";
/// `chunk_index` value reserved for the manifest frame of a file.
const FILE_INDEX_MANIFEST: u32 = u32::MAX;
/// `chunk_index` value reserved for the receiver's receipt frame.
const FILE_INDEX_RECEIPT: u32 = u32::MAX - 1;
/// File index the initiator uses; the responder's own file is index 1.
const INDEX_INITIATOR_FILE: u32 = 0;
const INDEX_RESPONDER_FILE: u32 = 1;
/// Size of the file the Windows side sends back.
const RETURN_FILE_BYTES: usize = 1024 * 1024;
/// The receive window we ask the kernel for, on the listener so that accepted
/// sockets inherit it. At a 279 ms round trip a default-sized window caps a
/// transfer at well under 1 MiB/s, and Windows auto-tuning only grows a window
/// on a connection clean enough to grow into, which a bad link never is.
const RECEIVE_BUFFER: usize = 4 * 1024 * 1024;

struct Frame {
    session: [u8; 16],
    file_index: u32,
    chunk_index: u32,
    payload: Vec<u8>,
}

fn write_frame(
    w: &mut impl Write,
    session: &[u8; 16],
    file_index: u32,
    chunk_index: u32,
    payload: &[u8],
) -> io::Result<()> {
    let digest: [u8; 32] = Sha256::digest(payload).into();
    let mut header = [0u8; HEADER_LEN];
    header[0..16].copy_from_slice(session);
    header[16..20].copy_from_slice(&file_index.to_be_bytes());
    header[20..24].copy_from_slice(&chunk_index.to_be_bytes());
    header[24..28].copy_from_slice(&(payload.len() as u32).to_be_bytes());
    header[28..60].copy_from_slice(&digest);
    w.write_all(&header)?;
    w.write_all(payload)
}

fn read_frame(r: &mut impl Read) -> io::Result<Frame> {
    let mut header = [0u8; HEADER_LEN];
    r.read_exact(&mut header)?;

    let mut session = [0u8; 16];
    session.copy_from_slice(&header[0..16]);
    let file_index = u32::from_be_bytes([header[16], header[17], header[18], header[19]]);
    let chunk_index = u32::from_be_bytes([header[20], header[21], header[22], header[23]]);
    let length = u32::from_be_bytes([header[24], header[25], header[26], header[27]]) as usize;

    if length > CHUNK_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("frame length {length} is larger than the {CHUNK_SIZE} byte chunk size"),
        ));
    }

    let mut payload = vec![0u8; length];
    r.read_exact(&mut payload)?;

    let digest: [u8; 32] = Sha256::digest(&payload).into();
    if digest[..] != header[28..60] {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("chunk {chunk_index} of file {file_index}: hash mismatch"),
        ));
    }

    Ok(Frame {
        session,
        file_index,
        chunk_index,
        payload,
    })
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn human_size(bytes: u64) -> String {
    const MIB: f64 = 1024.0 * 1024.0;
    format!("{:.1} MiB", bytes as f64 / MIB)
}

/// A file name sent by a peer is untrusted: keep only the last path component.
fn safe_file_name(raw: &str) -> String {
    // Treat both separators as separators whatever platform this is running on,
    // so the same name is accepted or rejected everywhere.
    let normalized = raw.replace('\\', "/");
    let base = normalized.rsplit('/').next().unwrap_or("");
    let cleaned: String = base
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '\0') && !c.is_control())
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "received.bin".to_string()
    } else {
        cleaned
    }
}

struct Received {
    session: [u8; 16],
    name: String,
    size: u64,
    sha256: String,
    path: PathBuf,
    network_time: Duration,
    disk_time: Duration,
}

fn receive_file(r: &mut impl Read, out_dir: &Path) -> io::Result<Received> {
    let manifest = read_frame(r)?;
    if manifest.file_index != FILE_INDEX_MANIFEST {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "expected a manifest frame, got file index {}",
                manifest.file_index
            ),
        ));
    }

    let manifest_json: Value = serde_json::from_slice(&manifest.payload).map_err(|e| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("manifest is not valid JSON: {e}"),
        )
    })?;
    let name = safe_file_name(manifest_json["name"].as_str().unwrap_or(""));
    let size = manifest_json["size"].as_u64().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, "manifest has no size")
    })?;
    let expected_sha = manifest_json["sha256"]
        .as_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "manifest has no sha256"))?
        .to_ascii_lowercase();

    println!("manifest  name={name} size={size} bytes sha256={expected_sha}");
    // The sender's own socket facts, carried in its manifest so one screen shows
    // both ends of the link. Absent when an older build sends the file.
    if let Some(peer) = manifest_json.get("socket") {
        let num = |key: &str| {
            peer[key]
                .as_u64()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "?".to_string())
        };
        let nodelay = match peer["nodelay"].as_bool() {
            Some(true) => "on",
            Some(false) => "off",
            None => "?",
        };
        println!(
            "          peer socket: send buffer {} bytes, receive buffer {} bytes, nodelay {nodelay}",
            num("send_buffer"),
            num("receive_buffer")
        );
    }

    fs::create_dir_all(out_dir)?;
    let path = out_dir.join(&name);
    let mut file = File::create(&path)?;

    let started = SystemTime::now();
    let step = (size / 10).max(1);
    let mut next_report = step;
    let mut network_time = Duration::ZERO;
    let mut disk_time = Duration::ZERO;

    let mut hasher = Sha256::new();
    let mut written: u64 = 0;
    let mut expected_chunk: u32 = 0;

    // A failed transfer must not leave a half-written file behind pretending to be one.
    let outcome: io::Result<()> = (|| {
    while written < size {
        let network_started = Instant::now();
        let frame = read_frame(r)?;
        network_time += network_started.elapsed();
        if frame.file_index != INDEX_INITIATOR_FILE {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("unexpected file index {} during transfer", frame.file_index),
            ));
        }
        if frame.chunk_index != expected_chunk {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "out of order chunk: expected {expected_chunk}, got {}",
                    frame.chunk_index
                ),
            ));
        }
        if frame.payload.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "empty data frame",
            ));
        }
        hasher.update(&frame.payload);
        let disk_started = Instant::now();
        file.write_all(&frame.payload)?;
        disk_time += disk_started.elapsed();
        written += frame.payload.len() as u64;
        expected_chunk += 1;

        if written >= next_report || written == size {
            let elapsed = started.elapsed().map(|d| d.as_secs_f64()).unwrap_or(0.0);
            let rate = if elapsed > 0.0 {
                written as f64 / (1024.0 * 1024.0) / elapsed
            } else {
                0.0
            };
            println!(
                "  receiving {:>3}%  {} of {}  ({:.1} MiB/s)",
                written * 100 / size.max(1),
                human_size(written),
                human_size(size),
                rate
            );
            while next_report <= written && next_report < size {
                next_report += step;
            }
        }
    }
    Ok(())
    })();

    if let Err(error) = outcome {
        drop(file);
        let _ = fs::remove_file(&path);
        return Err(error);
    }

    file.flush()?;
    drop(file);

    if written != size {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("received {written} bytes, manifest said {size}"),
        ));
    }

    let actual: [u8; 32] = hasher.finalize().into();
    let actual_hex = hex(&actual);
    if actual_hex != expected_sha {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("file hash mismatch: got {actual_hex}, manifest said {expected_sha}"),
        ));
    }

    Ok(Received {
        session: manifest.session,
        name,
        size,
        sha256: actual_hex,
        path,
        network_time,
        disk_time,
    })
}

fn send_file(
    w: &mut impl Write,
    session: &[u8; 16],
    file_index: u32,
    name: &str,
    data: &[u8],
) -> io::Result<String> {
    let digest: [u8; 32] = Sha256::digest(data).into();
    let sha = hex(&digest);
    let manifest = json!({
        "name": name,
        "size": data.len(),
        "sha256": sha,
    });
    let manifest_bytes = serde_json::to_vec(&manifest).map_err(io::Error::other)?;
    write_frame(w, session, FILE_INDEX_MANIFEST, file_index, &manifest_bytes)?;

    for (index, chunk) in data.chunks(CHUNK_SIZE).enumerate() {
        write_frame(w, session, file_index, index as u32, chunk)?;
    }
    w.flush()?;
    Ok(sha)
}

fn send_receipt(w: &mut impl Write, session: &[u8; 16], size: u64, sha256: &str) -> io::Result<()> {
    let receipt = json!({ "ok": true, "size": size, "sha256": sha256 });
    let bytes = serde_json::to_vec(&receipt).map_err(io::Error::other)?;
    write_frame(w, session, FILE_INDEX_RECEIPT, 0, &bytes)?;
    w.flush()
}

/// Deterministic filler for the file that goes back to the phone. The spike only
/// needs bytes with a stable hash, not cryptographic randomness.
fn filler(len: usize, seed: u64) -> Vec<u8> {
    let mut state = seed | 1;
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        out.push((state & 0xff) as u8);
    }
    out
}

fn device_name() -> String {
    let raw = env::var("COMPUTERNAME")
        .or_else(|_| env::var("HOSTNAME"))
        .unwrap_or_else(|_| "barid-desktop".to_string());
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' })
        .collect();
    if cleaned.is_empty() {
        "barid-desktop".to_string()
    } else {
        cleaned
    }
}

fn handle_connection(stream: TcpStream, out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    stream.set_nodelay(true)?;
    // Belt and braces: an accepted socket on some platforms keeps the buffer the
    // listener was given, but asking again costs nothing and the read-back below
    // reports what we actually got.
    let accepted = socket2::SockRef::from(&stream);
    let _ = accepted.set_recv_buffer_size(RECEIVE_BUFFER);
    let peer = stream
        .peer_addr()
        .map(|a| a.to_string())
        .unwrap_or_else(|_| "unknown".to_string());
    println!("\nconnection from {peer}");
    println!(
        "          receive buffer {} bytes, nodelay on",
        accepted.recv_buffer_size().unwrap_or(0)
    );

    let mut reader = BufReader::with_capacity(CHUNK_SIZE, stream.try_clone()?);
    let mut writer = BufWriter::with_capacity(CHUNK_SIZE, stream.try_clone()?);

    let started = SystemTime::now();
    let received = receive_file(&mut reader, out_dir)?;
    let elapsed = started.elapsed().map(|d| d.as_secs_f64()).unwrap_or(0.0);

    println!("received  name={} size={} bytes ({}) sha256={}",
        received.name, received.size, human_size(received.size), received.sha256);
    println!("          written to {}", received.path.display());
    println!(
        "          {:.1}s waiting on the network, {:.1}s writing to disk",
        received.network_time.as_secs_f64(),
        received.disk_time.as_secs_f64()
    );
    if elapsed > 0.0 {
        println!("          {:.1} MiB/s", received.size as f64 / (1024.0 * 1024.0) / elapsed);
    }

    // Tell the sender what actually landed on disk, so it can compare.
    send_receipt(&mut writer, &received.session, received.size, &received.sha256)?;

    // Send one file back over the same connection, so both directions are proven.
    let return_name = "barid-return.bin";
    let data = filler(RETURN_FILE_BYTES, 0x5eed_1234_abcd_0001);
    let return_sha = send_file(
        &mut writer,
        &received.session,
        INDEX_RESPONDER_FILE,
        return_name,
        &data,
    )?;
    println!(
        "sent      name={} size={} bytes ({}) sha256={}",
        return_name,
        data.len(),
        human_size(data.len() as u64),
        return_sha
    );

    writer.flush()?;
    Ok(())
}

fn advertise(transfer_port: u16) -> Result<ServiceDaemon, Box<dyn std::error::Error>> {
    let daemon = ServiceDaemon::new()?;
    let host = device_name();
    let instance = format!("Barid-{host}");
    let host_name = format!("{host}.local.");

    let mut properties: HashMap<String, String> = HashMap::new();
    properties.insert("v".to_string(), "1".to_string());
    properties.insert("name".to_string(), host.chars().take(64).collect());
    properties.insert("dev".to_string(), "desktop".to_string());
    properties.insert("port".to_string(), transfer_port.to_string());
    properties.insert("caps".to_string(), "spike".to_string());

    let service = ServiceInfo::new(
        SERVICE_TYPE,
        &instance,
        &host_name,
        (),
        DISCOVERY_PORT,
        properties,
    )?
    .enable_addr_auto();
    println!("  advertised  {}", service.get_fullname());
    daemon.register(service)?;
    Ok(daemon)
}

/// Binds the transfer listener with a receive buffer set before the handshake, so
/// window scaling is negotiated for the window we actually want.
fn bind_listener() -> io::Result<TcpListener> {
    let socket = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))?;
    socket.set_reuse_address(true)?;
    socket.set_recv_buffer_size(RECEIVE_BUFFER)?;
    socket.bind(&"0.0.0.0:0".parse::<std::net::SocketAddr>().unwrap().into())?;
    socket.listen(128)?;
    Ok(socket.into())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let listener = bind_listener()?;
    let transfer_port = listener.local_addr()?.port();

    let out_dir = env::current_dir()?.join("barid-received");

    let no_mdns = env::args().any(|arg| arg == "--no-mdns");

    println!("Barid spike - Windows side (unauthenticated transport proof)");

    // Kept alive for the whole run: dropping the daemon withdraws the service.
    let _mdns = if no_mdns {
        println!("  advertised  nothing (--no-mdns)");
        None
    } else {
        Some(advertise(transfer_port)?)
    };
    println!("  discovery   port {DISCOVERY_PORT} (mDNS SRV)");
    println!("  transfer    port {transfer_port} (advertised in TXT \"port\")");
    println!("  receiving into {}", out_dir.display());
    println!();
    println!("Press the button in the Android app. Ctrl+C to quit.");

    for incoming in listener.incoming() {
        match incoming {
            Ok(stream) => {
                if let Err(error) = handle_connection(stream, &out_dir) {
                    eprintln!("transfer failed: {error}");
                }
            }
            Err(error) => eprintln!("accept failed: {error}"),
        }
        println!("\nwaiting for the next transfer (Ctrl+C to quit)");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same file the Kotlin JVM tests read: if the two encoders ever disagree,
    /// one of them fails in CI instead of on someone's network.
    const VECTORS: &str = include_str!("../../wire/golden-vectors.json");

    fn unhex(text: &str) -> Vec<u8> {
        assert!(text.len() % 2 == 0, "odd-length hex");
        let mut out = Vec::with_capacity(text.len() / 2);
        let bytes = text.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            let pair = std::str::from_utf8(&bytes[i..i + 2]).unwrap();
            out.push(u8::from_str_radix(pair, 16).expect("valid hex"));
            i += 2;
        }
        out
    }

    #[test]
    fn the_golden_vectors_are_the_format_this_code_writes() {
        let doc: Value = serde_json::from_str(VECTORS).expect("vectors parse");
        assert_eq!(doc["header_len"].as_u64().unwrap() as usize, HEADER_LEN);
        assert_eq!(doc["chunk_size"].as_u64().unwrap() as usize, CHUNK_SIZE);
        assert_eq!(
            doc["manifest_file_index"].as_u64().unwrap(),
            FILE_INDEX_MANIFEST as u64
        );
        assert_eq!(
            doc["receipt_file_index"].as_u64().unwrap(),
            FILE_INDEX_RECEIPT as u64
        );

        for vector in doc["vectors"].as_array().unwrap() {
            let name = vector["name"].as_str().unwrap();
            let mut session = [0u8; 16];
            session.copy_from_slice(&unhex(vector["session"].as_str().unwrap()));
            let file_index = vector["file_index"].as_u64().unwrap() as u32;
            let chunk_index = vector["chunk_index"].as_u64().unwrap() as u32;
            let payload = unhex(vector["payload"].as_str().unwrap());
            let expected = unhex(vector["frame"].as_str().unwrap());

            let mut encoded = Vec::new();
            write_frame(&mut encoded, &session, file_index, chunk_index, &payload).unwrap();
            assert_eq!(encoded, expected, "the encoder disagrees with vector \"{name}\"");

            let mut cursor = &expected[..];
            let decoded = read_frame(&mut cursor).unwrap();
            assert_eq!(decoded.session, session, "session, vector \"{name}\"");
            assert_eq!(decoded.file_index, file_index, "file index, vector \"{name}\"");
            assert_eq!(decoded.chunk_index, chunk_index, "chunk index, vector \"{name}\"");
            assert_eq!(decoded.payload, payload, "payload, vector \"{name}\"");
        }
    }

    #[test]
    fn a_flipped_bit_in_a_vector_is_rejected() {
        let doc: Value = serde_json::from_str(VECTORS).expect("vectors parse");
        let wanted = doc["corrupt"]["from_vector"].as_str().unwrap();
        let vector = doc["vectors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["name"].as_str() == Some(wanted))
            .expect("the corrupt case names a real vector");
        let mut frame = unhex(vector["frame"].as_str().unwrap());
        let last = frame.len() - 1;
        frame[last] ^= 0x01;

        let mut cursor = &frame[..];
        assert!(read_frame(&mut cursor).is_err());
    }

    #[test]
    fn header_is_sixty_bytes_and_round_trips() {
        let mut out = Vec::new();
        write_frame(&mut out, &[7u8; 16], 0, 3, b"hello").unwrap();
        assert_eq!(HEADER_LEN, 60);
        assert_eq!(out.len(), HEADER_LEN + 5);

        let mut cursor = &out[..];
        let frame = read_frame(&mut cursor).unwrap();
        assert_eq!(frame.session, [7u8; 16]);
        assert_eq!(frame.file_index, 0);
        assert_eq!(frame.chunk_index, 3);
        assert_eq!(frame.payload, b"hello");
    }

    struct FailingReader {
        data: Vec<u8>,
        position: usize,
    }

    impl Read for FailingReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.position >= self.data.len() {
                return Err(io::Error::new(io::ErrorKind::ConnectionReset, "the peer went away"));
            }
            let take = std::cmp::min(buf.len(), self.data.len() - self.position);
            buf[..take].copy_from_slice(&self.data[self.position..self.position + take]);
            self.position += take;
            Ok(take)
        }
    }

    #[test]
    fn a_failed_transfer_leaves_no_file_behind() {
        let dir = std::env::temp_dir().join(format!("barid-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        let payload = b"half a file".to_vec();
        let sha = hex(&Sha256::digest(&payload));
        let manifest = serde_json::to_vec(&json!({
            "name": "partial.bin",
            "size": 1_000_000u64,
            "sha256": sha,
        }))
        .unwrap();

        let mut bytes = Vec::new();
        write_frame(&mut bytes, &[0u8; 16], FILE_INDEX_MANIFEST, 0, &manifest).unwrap();
        write_frame(&mut bytes, &[0u8; 16], INDEX_INITIATOR_FILE, 0, &payload).unwrap();

        let mut reader = FailingReader {
            data: bytes,
            position: 0,
        };
        let result = receive_file(&mut reader, &dir);
        assert!(result.is_err(), "a truncated transfer must not succeed");
        assert!(
            !dir.join("partial.bin").exists(),
            "a failed transfer must not leave a partial file behind"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_corrupted_chunk_is_rejected() {
        let mut out = Vec::new();
        write_frame(&mut out, &[1u8; 16], 0, 0, b"payload").unwrap();
        out[HEADER_LEN] ^= 0xff;
        let mut cursor = &out[..];
        assert!(read_frame(&mut cursor).is_err());
    }

    #[test]
    fn a_peer_cannot_name_a_file_outside_the_receive_directory() {
        assert_eq!(safe_file_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_file_name("C:\\Windows\\system32\\evil.dll"), "evil.dll");
        assert_eq!(safe_file_name(".."), "received.bin");
        assert_eq!(safe_file_name(""), "received.bin");
    }
}
