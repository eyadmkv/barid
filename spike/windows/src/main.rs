//! Barid spike, Windows side.
//!
//! Advertises `_barid._tcp` over mDNS with its listener port in the SRV record, so
//! the phone app finds it the same way it finds another phone. By default it
//! receives one file, verifies it and reports the hash back, then stops, which is
//! exactly what the phone app does; `--reply` restores the old two-file exchange.
//! `send <file>` makes it the sending end, so one phone can test receiving.
//!
//! The wire format is written down in ../PROTOCOL-SPIKE.md and this file is the
//! reference implementation of it. This build is unauthenticated: it proves the
//! transport works, not that it is safe.

use std::collections::HashMap;
use std::env;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Seek, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use socket2::{Domain, Protocol, Socket, Type};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// Fixed frame header: 16 + 4 + 4 + 4 + 32 = 60 bytes.
const HEADER_LEN: usize = 60;
/// Payload size of every data frame except the last one of a file.
const CHUNK_SIZE: usize = 512 * 1024;
const SERVICE_TYPE: &str = "_barid._tcp.local.";
/// `chunk_index` value reserved for the manifest frame of a file.
const FILE_INDEX_MANIFEST: u32 = u32::MAX;
/// `chunk_index` value reserved for the receiver's receipt frame.
const FILE_INDEX_RECEIPT: u32 = u32::MAX - 1;
/// `file_index` value reserved for a resume negotiation frame. Sent by a sender
/// before its manifest ("what do you already hold for this identity?") and
/// answered by the receiver with the byte offset it can resume from.
const FILE_INDEX_RESUME: u32 = u32::MAX - 2;
/// Where unfinished transfers live, so a later attempt finds them.
const PARTIAL_DIR: &str = ".barid-partial";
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

/// A file's identity has to survive a rename, so it is the content hash plus the
/// size when the hash is known, and the name plus the size when it is not. The
/// sender always knows its own hash before it sends, so the fallback only covers
/// a peer that predates the resume frame.
fn identity_for(sha256: Option<&str>, name: &str, size: u64) -> String {
    match sha256.map(str::trim).filter(|sha| !sha.is_empty()) {
        Some(sha) => format!("{}-{size}", sha.to_ascii_lowercase()),
        None => {
            let digest: [u8; 32] = Sha256::digest(name.as_bytes()).into();
            format!("name-{}-{size}", &hex(&digest)[..32])
        }
    }
}

fn partial_paths(out_dir: &Path, identity: &str) -> (PathBuf, PathBuf) {
    let dir = out_dir.join(PARTIAL_DIR);
    (
        dir.join(format!("{identity}.part")),
        dir.join(format!("{identity}.json")),
    )
}

/// How many whole chunks of this file we already hold. Whichever of the file
/// length and the recorded length is smaller wins, so a crash between the write
/// and the metadata update can never claim bytes that are not there.
fn partial_offset(out_dir: &Path, identity: &str) -> u64 {
    let (part, meta) = partial_paths(out_dir, identity);
    let on_disk = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    let recorded = fs::read(&meta)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|json| json["bytes"].as_u64())
        .unwrap_or(0);
    let held = on_disk.min(recorded);
    (held / CHUNK_SIZE as u64) * CHUNK_SIZE as u64
}

fn write_partial_meta(
    out_dir: &Path,
    identity: &str,
    name: &str,
    size: u64,
    sha256: &str,
    bytes: u64,
) -> io::Result<()> {
    let (_, meta) = partial_paths(out_dir, identity);
    if let Some(parent) = meta.parent() {
        fs::create_dir_all(parent)?;
    }
    let body = json!({
        "name": name,
        "size": size,
        "sha256": sha256,
        "bytes": bytes,
    });
    fs::write(meta, serde_json::to_vec(&body)?)
}

/// Answer "what do you already hold for this identity?" without touching the wire
/// format: the payload is JSON in both directions.
fn answer_resume(query: &Frame, out_dir: &Path) -> io::Result<Value> {
    let asked: Value = serde_json::from_slice(&query.payload).map_err(|e| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("resume query is not valid JSON: {e}"),
        )
    })?;
    let name = safe_file_name(asked["name"].as_str().unwrap_or(""));
    let size = asked["size"].as_u64().unwrap_or(0);
    let sha = asked["sha256"].as_str().unwrap_or("");
    let identity = identity_for(Some(sha), &name, size);
    let offset = if size == 0 {
        0
    } else {
        partial_offset(out_dir, &identity).min(size)
    };
    println!(
        "          resume: peer asks about {name} ({size} bytes), we hold {} ({:.0}%)",
        human_size(offset),
        if size == 0 { 0.0 } else { offset as f64 * 100.0 / size as f64 }
    );
    Ok(json!({
        "identity": identity,
        "offset": offset,
        "size": size,
        "name": name,
    }))
}

struct Received {
    session: [u8; 16],
    name: String,
    size: u64,
    sha256: String,
    path: PathBuf,
    network_time: Duration,
    disk_time: Duration,
    resumed_from: u64,
    /// False when the whole-file hash did not match, which throws the partial away.
    ok: bool,
}

fn receive_file(r: &mut impl Read, out_dir: &Path, manifest: Frame) -> io::Result<Received> {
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

    // Our own partial store is the authority on how much we hold; the sender was
    // told that number in the resume answer, so a disagreement is a protocol fault
    // and not something to paper over.
    let identity = identity_for(Some(&expected_sha), &name, size);
    let held = partial_offset(out_dir, &identity).min(size);
    let claimed = manifest_json["offset"].as_u64().unwrap_or(0);
    if claimed != held {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("sender says it resumes at {claimed} but we hold {held}"),
        ));
    }
    let (part, meta) = partial_paths(out_dir, &identity);
    if let Some(parent) = part.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut file = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .read(true)
        .open(&part)?;
    file.set_len(held)?;
    if held > 0 {
        file.seek(io::SeekFrom::Start(held))?;
        println!("          resuming from {}", human_size(held));
    }

    let started = SystemTime::now();
    let step = (size / 10).max(1);
    let mut next_report = held + step;
    let mut network_time = Duration::ZERO;
    let mut disk_time = Duration::ZERO;

    let mut written: u64 = held;
    let mut expected_chunk: u32 = (held / CHUNK_SIZE as u64) as u32;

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
                return Err(io::Error::new(io::ErrorKind::InvalidData, "empty data frame"));
            }
            let disk_started = Instant::now();
            file.write_all(&frame.payload)?;
            disk_time += disk_started.elapsed();
            written += frame.payload.len() as u64;
            expected_chunk += 1;

            if written >= next_report || written == size {
                let elapsed = started.elapsed().map(|d| d.as_secs_f64()).unwrap_or(0.0);
                let rate = if elapsed > 0.0 {
                    (written - held) as f64 / (1024.0 * 1024.0) / elapsed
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
        // A drop is not a failure of the file: keep what we have so the next
        // attempt resumes instead of starting over.
        drop(file);
        let _ = write_partial_meta(out_dir, &identity, &name, size, &expected_sha, written);
        println!(
            "          kept {} for the next attempt ({error})",
            human_size(written)
        );
        return Err(error);
    }

    file.flush()?;
    drop(file);

    if written != size {
        let _ = write_partial_meta(out_dir, &identity, &name, size, &expected_sha, written);
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("received {written} bytes, manifest said {size}"),
        ));
    }

    // The hash is over the whole file on disk, prefix included, not over the
    // chunks that happened to arrive in this attempt.
    let mut hasher = Sha256::new();
    {
        let mut whole = File::open(&part)?;
        io::copy(&mut whole, &mut hasher)?;
    }
    let actual_hex = hex(&hasher.finalize());

    if actual_hex != expected_sha {
        // A resumed file that does not match is thrown away rather than kept, and
        // the sender is told to start again from zero.
        let _ = fs::remove_file(&part);
        let _ = fs::remove_file(&meta);
        println!(
            "          hash mismatch after resuming from {}: got {actual_hex}, manifest said {expected_sha}",
            human_size(held)
        );
        return Ok(Received {
            session: manifest.session,
            name,
            size,
            sha256: actual_hex,
            path: PathBuf::new(),
            network_time,
            disk_time,
            resumed_from: held,
            ok: false,
        });
    }

    let path = out_dir.join(&name);
    if path.exists() {
        fs::remove_file(&path)?;
    }
    fs::rename(&part, &path)?;
    let _ = fs::remove_file(&meta);

    Ok(Received {
        session: manifest.session,
        name,
        size,
        sha256: actual_hex,
        path,
        network_time,
        disk_time,
        resumed_from: held,
        ok: true,
    })
}

/// Sends one file, asking the peer first what it already holds so a second
/// attempt continues instead of restarting.
fn send_file(
    w: &mut impl Write,
    r: &mut impl Read,
    session: &[u8; 16],
    file_index: u32,
    name: &str,
    data: &[u8],
) -> io::Result<(String, u64)> {
    let digest: [u8; 32] = Sha256::digest(data).into();
    let sha = hex(&digest);

    let query = json!({ "sha256": sha, "size": data.len(), "name": name });
    write_frame(
        w,
        session,
        FILE_INDEX_RESUME,
        file_index,
        &serde_json::to_vec(&query).map_err(io::Error::other)?,
    )?;
    w.flush()?;
    let answer = read_frame(r)?;
    let offset = if answer.file_index == FILE_INDEX_RESUME {
        let json: Value = serde_json::from_slice(&answer.payload).unwrap_or(Value::Null);
        let asked = json["offset"].as_u64().unwrap_or(0).min(data.len() as u64);
        (asked / CHUNK_SIZE as u64) * CHUNK_SIZE as u64
    } else {
        0
    };
    if offset > 0 {
        println!("          peer holds {} of this file, resuming", human_size(offset));
    }

    let manifest = json!({
        "name": name,
        "size": data.len(),
        "sha256": sha,
        "offset": offset,
    });
    let manifest_bytes = serde_json::to_vec(&manifest).map_err(io::Error::other)?;
    write_frame(w, session, FILE_INDEX_MANIFEST, file_index, &manifest_bytes)?;

    for (index, chunk) in data.chunks(CHUNK_SIZE).enumerate() {
        if (index as u64) * CHUNK_SIZE as u64 >= offset {
            write_frame(w, session, file_index, index as u32, chunk)?;
        }
    }
    w.flush()?;
    Ok((sha, offset))
}

fn send_receipt(
    w: &mut impl Write,
    session: &[u8; 16],
    size: u64,
    sha256: &str,
    resumed_from: u64,
    ok: bool,
) -> io::Result<()> {
    let receipt = json!({
        "ok": ok,
        "size": size,
        "sha256": sha256,
        "resumed_from": resumed_from,
        "restart": !ok,
    });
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

fn handle_connection(
    stream: TcpStream,
    out_dir: &Path,
    reply: bool,
) -> Result<(), Box<dyn std::error::Error>> {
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

    // A sender that supports resume asks before it sends anything. Answer it and
    // then read the manifest that follows; a sender that does not ask goes
    // straight to its manifest, which is what the first frame is in that case.
    let first = read_frame(&mut reader)?;
    let manifest = if first.file_index == FILE_INDEX_RESUME {
        let answer = answer_resume(&first, out_dir)?;
        write_frame(
            &mut writer,
            &first.session,
            FILE_INDEX_RESUME,
            0,
            &serde_json::to_vec(&answer).map_err(io::Error::other)?,
        )?;
        writer.flush()?;
        read_frame(&mut reader)?
    } else {
        first
    };

    let started = SystemTime::now();
    let received = receive_file(&mut reader, out_dir, manifest)?;
    let elapsed = started.elapsed().map(|d| d.as_secs_f64()).unwrap_or(0.0);

    if !received.ok {
        // Tell the sender to start again from zero; this attempt's bytes are gone.
        send_receipt(
            &mut writer,
            &received.session,
            received.size,
            &received.sha256,
            received.resumed_from,
            false,
        )?;
        println!("          discarded; the sender will restart from zero");
        return Ok(());
    }

    println!("received  name={} size={} bytes ({}) sha256={}{}",
        received.name, received.size, human_size(received.size), received.sha256,
        if received.resumed_from > 0 {
            format!(" (resumed from {})", human_size(received.resumed_from))
        } else {
            String::new()
        });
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
    send_receipt(
        &mut writer,
        &received.session,
        received.size,
        &received.sha256,
        received.resumed_from,
        true,
    )?;

    if !reply {
        // The phone app is both ends now and expects one file per connection, so by
        // default this harness stops after the receipt. --reply restores the old
        // two-file exchange that the cross-implementation tests exercise.
        println!("          done; no reply file (this is the default for the phone app)");
        return Ok(());
    }

    // Send one file back over the same connection, so both directions are proven.
    // The phone acknowledges it with the same receipt frame its own file gets, so a
    // hash failure here is retried inside this run instead of at the next one. The
    // retry is a bounded two-pass loop around the whole file, never inside the chunk
    // loop, so it cannot spin.
    let return_name = "barid-return.bin";
    let data = filler(RETURN_FILE_BYTES, 0x5eed_1234_abcd_0001);
    for attempt in 1..=2u8 {
        let (return_sha, return_offset) = send_file(
            &mut writer,
            &mut reader,
            &received.session,
            INDEX_RESPONDER_FILE,
            return_name,
            &data,
        )?;
        println!(
            "sent      name={} size={} bytes ({}) sha256={}{}{}",
            return_name,
            data.len(),
            human_size(data.len() as u64),
            return_sha,
            if return_offset > 0 {
                format!(" (resumed from {})", human_size(return_offset))
            } else {
                String::new()
            },
            if attempt > 1 { " (retry)" } else { "" }
        );
        writer.flush()?;

        // The phone's receipt for the reply file. A build from before this frame
        // exists says nothing, which is not an error: the bytes went either way.
        let verdict = match read_frame(&mut reader) {
            Ok(frame) if frame.file_index == FILE_INDEX_RECEIPT => {
                let json: Value = serde_json::from_slice(&frame.payload).unwrap_or(Value::Null);
                let ok = json["ok"].as_bool().unwrap_or(false)
                    && json["sha256"]
                        .as_str()
                        .map(|sha| sha.eq_ignore_ascii_case(&return_sha))
                        .unwrap_or(false);
                Some(ok)
            }
            Ok(other) => {
                println!(
                    "          expected a receipt for the reply file, got file index {}",
                    other.file_index
                );
                None
            }
            Err(error) => {
                println!(
                    "          no receipt for the reply file ({error}); the phone's build predates it"
                );
                None
            }
        };

        match verdict {
            Some(true) => {
                println!("          the phone confirms the reply file");
                break;
            }
            Some(false) if attempt == 1 => {
                println!("          the phone rejected the reply file, sending it again once");
            }
            Some(false) => {
                println!("          the phone rejected the reply file twice; it starts over next time");
                break;
            }
            None => break,
        }
    }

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

    // The SRV record carries the port to connect to, which is what a DNS-SD client
    // uses; the TXT record repeats it for anything reading only that. An earlier
    // build put the fixed discovery port here, which meant a peer had to know to
    // look in TXT instead.
    let service = ServiceInfo::new(
        SERVICE_TYPE,
        &instance,
        &host_name,
        (),
        transfer_port,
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
    let args: Vec<String> = env::args().skip(1).collect();
    let no_mdns = args.iter().any(|arg| arg == "--no-mdns");
    let reply = args.iter().any(|arg| arg == "--reply");

    // `send <file>` turns the harness into the sending end, so one phone can test
    // receiving too. `--to <part of the name>` picks between several phones.
    let mut send_path: Option<String> = None;
    let mut to: Option<String> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "send" if index + 1 < args.len() => {
                send_path = Some(args[index + 1].clone());
                index += 1;
            }
            "--to" if index + 1 < args.len() => {
                to = Some(args[index + 1].clone());
                index += 1;
            }
            _ => {}
        }
        index += 1;
    }

    println!("Barid test harness, not the product. It exists so one phone can be tested.");

    if let Some(path) = send_path {
        return send_to_phone(&path, to.as_deref());
    }

    let listener = bind_listener()?;
    let transfer_port = listener.local_addr()?.port();

    let out_dir = env::current_dir()?.join("barid-received");

    println!("  mode        receive one file, then stop (add --reply to send one back)");
    if reply {
        println!("  reply       on: one 1 MiB file goes back after the receipt");
    }

    // Kept alive for the whole run: dropping the daemon withdraws the service.
    let _mdns = if no_mdns {
        println!("  advertised  nothing (--no-mdns)");
        None
    } else {
        Some(advertise(transfer_port)?)
    };
    println!("  transfer    port {transfer_port} (also in the mDNS SRV record)");
    println!("  receiving into {}", out_dir.display());
    println!();
    println!("Open Barid on the phone, wait for this machine to appear in its list, then send.");
    println!("Ctrl+C to quit.");

    for incoming in listener.incoming() {
        match incoming {
            Ok(stream) => {
                if let Err(error) = handle_connection(stream, &out_dir, reply) {
                    eprintln!("transfer failed: {error}");
                }
            }
            Err(error) => eprintln!("accept failed: {error}"),
        }
        println!("\nwaiting for the next transfer (Ctrl+C to quit)");
    }

    Ok(())
}

/// Sends one file to a phone that is advertising itself, which is how the receive
/// side of the app gets tested with a single phone.
fn send_to_phone(path: &str, to: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
    let file = Path::new(path);
    let data = fs::read(file)?;
    if data.len() > 512 * 1024 * 1024 {
        return Err("the harness only sends files up to 512 MB; it holds the file in memory".into());
    }
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "harness-send.bin".to_string());
    let digest: [u8; 32] = Sha256::digest(&data).into();
    let sha = hex(&digest);
    println!(
        "  sending     {name} ({}), sha256 {sha}",
        human_size(data.len() as u64)
    );

    println!("  looking     for a phone advertising {SERVICE_TYPE} for up to 10 seconds ...");
    let daemon = ServiceDaemon::new()?;
    let events = daemon.browse(SERVICE_TYPE)?;
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut chosen = None;
    while Instant::now() < deadline {
        let left = deadline.saturating_duration_since(Instant::now());
        match events.recv_timeout(left) {
            Ok(ServiceEvent::ServiceResolved(info)) => {
                let label = info.get_fullname().to_string();
                if let Some(want) = to {
                    if !label.to_lowercase().contains(&want.to_lowercase()) {
                        continue;
                    }
                }
                let addresses = info.get_addresses_v4();
                println!(
                    "  found       {label} at {:?} port {}",
                    addresses,
                    info.get_port()
                );
                chosen = Some(info);
                break;
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    let info = chosen.ok_or("no phone answered the browse; is the Barid app open on it?")?;
    let address = info
        .get_addresses_v4()
        .into_iter()
        .next()
        .ok_or("the phone advertised no IPv4 address")?;
    let stream = TcpStream::connect((address, info.get_port()))?;
    stream.set_nodelay(true)?;
    println!("  connected   {address}:{}", info.get_port());

    let mut reader = BufReader::with_capacity(CHUNK_SIZE, stream.try_clone()?);
    let mut writer = BufWriter::with_capacity(CHUNK_SIZE, stream.try_clone()?);
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
        .to_le_bytes();
    let mut session = [0u8; 16];
    session.copy_from_slice(&now[..16]);

    let (sent_sha, offset) = send_file(
        &mut writer,
        &mut reader,
        &session,
        INDEX_INITIATOR_FILE,
        &name,
        &data,
    )?;
    writer.flush()?;
    if offset > 0 {
        println!("  resumed     the phone already held {}", human_size(offset));
    }

    let receipt = read_frame(&mut reader)?;
    if receipt.file_index != FILE_INDEX_RECEIPT {
        return Err(format!("expected a receipt, got file index {}", receipt.file_index).into());
    }
    let json: Value = serde_json::from_slice(&receipt.payload).unwrap_or(Value::Null);
    let ok = json["ok"].as_bool().unwrap_or(false)
        && json["sha256"]
            .as_str()
            .map(|value| value.eq_ignore_ascii_case(&sent_sha))
            .unwrap_or(false);
    if ok {
        println!("  done        the phone verified the file (sha256 matched)");
    } else {
        println!("  failed      the phone said: {}", json);
    }
    daemon.shutdown()?;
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

    fn deterministic(len: usize, seed: u64) -> Vec<u8> {
        filler(len, seed)
    }

    /// A manifest frame plus the data frames of `data`, starting at chunk `from`.
    fn stream(name: &str, data: &[u8], offset: u64, from: usize, extra: bool) -> Vec<u8> {
        let sha = hex(&Sha256::digest(data));
        let mut manifest = json!({
            "name": name,
            "size": data.len(),
            "sha256": sha,
        });
        if offset > 0 || extra {
            manifest["offset"] = json!(offset);
        }
        let mut bytes = Vec::new();
        write_frame(
            &mut bytes,
            &[0u8; 16],
            FILE_INDEX_MANIFEST,
            0,
            &serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        for (index, chunk) in data.chunks(CHUNK_SIZE).enumerate() {
            if index >= from {
                write_frame(&mut bytes, &[0u8; 16], INDEX_INITIATOR_FILE, index as u32, chunk)
                    .unwrap();
            }
        }
        bytes
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("barid-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_failed_transfer_keeps_the_partial_for_the_next_attempt() {
        let dir = scratch("partial-kept");
        let data = deterministic(CHUNK_SIZE * 2, 0x1234);
        let mut bytes = stream("partial.bin", &data, 0, 0, false);
        // Cut the stream after the manifest and the first chunk.
        let first_chunk_end = HEADER_LEN
            + serde_json::to_vec(&json!({
                "name": "partial.bin",
                "size": data.len(),
                "sha256": hex(&Sha256::digest(&data)),
            }))
            .unwrap()
            .len()
            + HEADER_LEN
            + CHUNK_SIZE;
        bytes.truncate(first_chunk_end);

        let mut reader = FailingReader {
            data: bytes,
            position: 0,
        };
        let manifest = read_frame(&mut reader).unwrap();
        let result = receive_file(&mut reader, &dir, manifest);
        assert!(result.is_err(), "a truncated transfer must not succeed");
        assert!(
            !dir.join("partial.bin").exists(),
            "a failed transfer must not leave a finished-looking file behind"
        );

        let identity = identity_for(Some(&hex(&Sha256::digest(&data))), "partial.bin", data.len() as u64);
        assert_eq!(
            partial_offset(&dir, &identity),
            CHUNK_SIZE as u64,
            "the bytes that did arrive must be kept for the next attempt"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_second_attempt_resumes_from_the_partial_and_verifies_the_whole_file() {
        let dir = scratch("resume");
        let data = deterministic(CHUNK_SIZE * 3 + 4096, 0x5eed);
        let sha = hex(&Sha256::digest(&data));

        // First attempt: manifest and one chunk, then the link dies.
        let mut bytes = stream("resume.bin", &data, 0, 0, false);
        let manifest_len = HEADER_LEN
            + serde_json::to_vec(&json!({
                "name": "resume.bin",
                "size": data.len(),
                "sha256": sha,
            }))
            .unwrap()
            .len();
        bytes.truncate(manifest_len + HEADER_LEN + CHUNK_SIZE);
        let mut first = FailingReader { data: bytes, position: 0 };
        let manifest = read_frame(&mut first).unwrap();
        assert!(receive_file(&mut first, &dir, manifest).is_err());

        // Second attempt: the sender resumes at the offset it was told.
        let identity = identity_for(Some(&sha), "resume.bin", data.len() as u64);
        let offset = partial_offset(&dir, &identity);
        assert_eq!(offset, CHUNK_SIZE as u64);

        let bytes = stream("resume.bin", &data, offset, (offset / CHUNK_SIZE as u64) as usize, true);
        let mut second = &bytes[..];
        let manifest = read_frame(&mut second).unwrap();
        let received = receive_file(&mut second, &dir, manifest).unwrap();

        assert!(received.ok);
        assert_eq!(received.resumed_from, offset);
        assert_eq!(received.sha256, sha, "the hash covers the whole file, prefix included");
        let written = fs::read(dir.join("resume.bin")).unwrap();
        assert_eq!(written.len(), data.len());
        assert_eq!(hex(&Sha256::digest(&written)), sha);
        assert!(
            !partial_paths(&dir, &identity).0.exists(),
            "the partial is renamed to the final name on success"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_resumed_file_that_fails_the_hash_is_discarded() {
        let dir = scratch("resume-bad");
        let data = deterministic(CHUNK_SIZE * 2, 0xbeef);
        let sha = hex(&Sha256::digest(&data));
        let identity = identity_for(Some(&sha), "bad.bin", data.len() as u64);
        let (part, meta) = partial_paths(&dir, &identity);
        fs::create_dir_all(part.parent().unwrap()).unwrap();
        // A prefix that is not the real content: the resume must catch it.
        fs::write(&part, vec![0u8; CHUNK_SIZE]).unwrap();
        write_partial_meta(&dir, &identity, "bad.bin", data.len() as u64, &sha, CHUNK_SIZE as u64)
            .unwrap();
        assert!(meta.exists());

        let bytes = stream("bad.bin", &data, CHUNK_SIZE as u64, 1, true);
        let mut reader = &bytes[..];
        let manifest = read_frame(&mut reader).unwrap();
        let received = receive_file(&mut reader, &dir, manifest).unwrap();

        assert!(!received.ok, "a resumed file with the wrong prefix must not be accepted");
        assert!(!dir.join("bad.bin").exists());
        assert!(!part.exists(), "the bad partial is thrown away");
        assert!(!meta.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn identity_survives_a_rename_and_falls_back_to_the_name() {
        let sha = "f38918c291288e8c6dacd59793613bca78fe98eb26b7e1836b2b5df7285f74b0";
        assert_eq!(
            identity_for(Some(sha), "before.bin", 100),
            identity_for(Some(sha), "after.bin", 100)
        );
        assert_ne!(
            identity_for(None, "before.bin", 100),
            identity_for(None, "after.bin", 100)
        );
        assert_ne!(
            identity_for(Some(sha), "same.bin", 100),
            identity_for(Some(sha), "same.bin", 101)
        );
    }

    #[test]
    fn a_rejected_reply_file_is_sent_again_in_the_same_run() {
        let dir = scratch("reply-retry");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server_dir = dir.clone();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            handle_connection(stream, &server_dir, true).map_err(|error| error.to_string())
        });

        let mut client = TcpStream::connect(addr).unwrap();
        let session = [9u8; 16];
        let payload = deterministic(CHUNK_SIZE + 17, 0x77);
        let sha = hex(&Sha256::digest(&payload));

        // The phone's own file, with the resume question first.
        write_frame(
            &mut client,
            &session,
            FILE_INDEX_RESUME,
            0,
            &serde_json::to_vec(&json!({"sha256": sha, "size": payload.len(), "name": "phone.bin"}))
                .unwrap(),
        )
        .unwrap();
        let answer = read_frame(&mut client).unwrap();
        assert_eq!(answer.file_index, FILE_INDEX_RESUME);
        write_frame(
            &mut client,
            &session,
            FILE_INDEX_MANIFEST,
            0,
            &serde_json::to_vec(&json!({
                "name": "phone.bin",
                "size": payload.len(),
                "sha256": sha,
                "offset": 0,
            }))
            .unwrap(),
        )
        .unwrap();
        for (index, chunk) in payload.chunks(CHUNK_SIZE).enumerate() {
            write_frame(&mut client, &session, INDEX_INITIATOR_FILE, index as u32, chunk).unwrap();
        }
        let receipt = read_frame(&mut client).unwrap();
        assert_eq!(receipt.file_index, FILE_INDEX_RECEIPT);
        let receipt_json: Value = serde_json::from_slice(&receipt.payload).unwrap();
        assert_eq!(receipt_json["ok"], json!(true));

        // The reply file: reject the first pass on purpose, accept the second.
        let mut pass = 0;
        loop {
            let query = read_frame(&mut client).unwrap();
            assert_eq!(query.file_index, FILE_INDEX_RESUME, "expected the reply resume query");
            write_frame(
                &mut client,
                &session,
                FILE_INDEX_RESUME,
                INDEX_RESPONDER_FILE,
                &serde_json::to_vec(&json!({"offset": 0u64})).unwrap(),
            )
            .unwrap();
            let manifest = read_frame(&mut client).unwrap();
            assert_eq!(manifest.file_index, FILE_INDEX_MANIFEST);
            let manifest_json: Value = serde_json::from_slice(&manifest.payload).unwrap();
            let size = manifest_json["size"].as_u64().unwrap();
            let mut got = 0u64;
            while got < size {
                let frame = read_frame(&mut client).unwrap();
                assert_eq!(frame.file_index, INDEX_RESPONDER_FILE);
                got += frame.payload.len() as u64;
            }
            pass += 1;
            let ok = pass == 2;
            write_frame(
                &mut client,
                &session,
                FILE_INDEX_RECEIPT,
                INDEX_RESPONDER_FILE,
                &serde_json::to_vec(&json!({
                    "ok": ok,
                    "size": size,
                    "sha256": manifest_json["sha256"],
                    "resumed_from": 0,
                    "restart": !ok,
                }))
                .unwrap(),
            )
            .unwrap();
            client.flush().unwrap();
            if ok {
                break;
            }
        }
        assert_eq!(pass, 2, "a rejected reply file must be sent again in the same run");
        drop(client);
        let outcome = server.join().unwrap();
        assert!(outcome.is_ok(), "the receiver failed: {:?}", outcome.err());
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
