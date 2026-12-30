package com.barid.spike

import android.app.Activity
import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import org.json.JSONObject
import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.EOFException
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.io.InputStream
import java.io.OutputStream
import java.net.InetSocketAddress
import java.net.Socket
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.Locale
import java.util.concurrent.Executors

/**
 * Barid spike, Android side.
 *
 * Discovery uses Android's NsdManager (the platform NSD API, which speaks mDNS
 * underneath) for the _caring._tcp service type. This app does not implement mDNS
 * itself. One button sends a 100 MiB file the app generates, receives a file back
 * over the same connection, and compares both SHA-256 values.
 */
class MainActivity : Activity() {

    private lateinit var status: TextView
    private lateinit var button: Button
    private val ui = Handler(Looper.getMainLooper())
    private val worker = Executors.newSingleThreadExecutor()
    private var nsdManager: NsdManager? = null
    private var discoveryListener: NsdManager.DiscoveryListener? = null

    private companion object {
        const val TAG = "BaridSpike"
        const val SERVICE_TYPE = "_caring._tcp"
        const val HEADER_LEN = 60
        const val CHUNK_SIZE = 512 * 1024
        const val SEND_BYTES = 100L * 1024 * 1024
        const val FILE_INDEX_MANIFEST = -1      // 0xFFFFFFFF
        const val FILE_INDEX_RECEIPT = -2       // 0xFFFFFFFE
        const val INDEX_INITIATOR_FILE = 0
        const val INDEX_RESPONDER_FILE = 1
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val layout = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(48, 120, 48, 48)
        }
        status = TextView(this).apply {
            text = getString(R.string.idle)
            textSize = 16f
        }
        button = Button(this).apply {
            text = getString(R.string.action)
            setOnClickListener { start() }
        }
        layout.addView(status)
        layout.addView(button)
        setContentView(ScrollView(this).apply { addView(layout) })

        nsdManager = getSystemService(Context.NSD_SERVICE) as NsdManager
    }

    override fun onDestroy() {
        discoveryListener?.let { listener ->
            try {
                nsdManager?.stopServiceDiscovery(listener)
            } catch (e: Exception) {
                Log.w(TAG, "stop discovery", e)
            }
        }
        discoveryListener = null
        worker.shutdownNow()
        super.onDestroy()
    }

    private fun start() {
        button.isEnabled = false
        setStatus(getString(R.string.searching))
        discover()
    }

    private fun discover() {
        val nsd = nsdManager ?: return

        val listener = object : NsdManager.DiscoveryListener {
            override fun onDiscoveryStarted(serviceType: String) {
                Log.i(TAG, "discovery started for $serviceType")
            }

            override fun onServiceFound(info: NsdServiceInfo) {
                Log.i(TAG, "service found: ${info.serviceName} ${info.serviceType}")
                if (!info.serviceType.startsWith(SERVICE_TYPE)) return
                if (discoveryListener == null) return // already handling the first one
                discoveryListener = null
                ui.post {
                    try {
                        nsd.stopServiceDiscovery(this)
                    } catch (e: Exception) {
                        Log.w(TAG, "stop discovery", e)
                    }
                }
                resolve(info)
            }

            override fun onServiceLost(info: NsdServiceInfo) {
                Log.i(TAG, "service lost: ${info.serviceName}")
            }

            override fun onDiscoveryStopped(serviceType: String) {
                Log.i(TAG, "discovery stopped for $serviceType")
            }

            override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) {
                discoveryListener = null
                setStatus("NOT FOUND - discovery could not start (NSD error $errorCode)")
                enableButton()
            }

            override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) {
                Log.w(TAG, "stop discovery failed: $errorCode")
            }
        }

        discoveryListener = listener
        try {
            nsd.discoverServices(SERVICE_TYPE, NsdManager.PROTOCOL_DNS_SD, listener)
        } catch (e: Exception) {
            discoveryListener = null
            setStatus("NOT FOUND - discovery could not start: ${e.message}")
            enableButton()
            return
        }

        ui.postDelayed({
            if (discoveryListener === listener) {
                discoveryListener = null
                try {
                    nsd.stopServiceDiscovery(listener)
                } catch (e: Exception) {
                    Log.w(TAG, "stop discovery", e)
                }
                setStatus(getString(R.string.not_found))
                enableButton()
            }
        }, 20_000)
    }

    private fun resolve(info: NsdServiceInfo) {
        val nsd = nsdManager ?: return

        @Suppress("DEPRECATION")
        nsd.resolveService(info, object : NsdManager.ResolveListener {
            override fun onResolveFailed(serviceInfo: NsdServiceInfo, errorCode: Int) {
                setStatus("NOT FOUND - found the device but could not resolve it (NSD error $errorCode)")
                enableButton()
            }

            override fun onServiceResolved(serviceInfo: NsdServiceInfo) {
                @Suppress("DEPRECATION")
                val host = serviceInfo.host?.hostAddress
                val txtPort = serviceInfo.attributes?.get("port")
                    ?.let { String(it, Charsets.US_ASCII) }
                    ?.toIntOrNull()
                val port = txtPort ?: serviceInfo.port
                if (host == null) {
                    setStatus("NOT FOUND - the device resolved without an address")
                    enableButton()
                    return
                }
                setStatus("found $host:$port - generating 100 MiB and sending ...")
                worker.execute { runTransfer(host, port) }
            }
        })
    }

    private fun runTransfer(host: String, port: Int) {
        try {
            val source = File(cacheDir, "barid-send.bin")
            val (sourceSha, sourceSize) = generateFile(source)
            setStatus("found $host:$port - sending ${mib(sourceSize)} ...")

            Socket().use { socket ->
                socket.connect(InetSocketAddress(host, port), 10_000)
                socket.soTimeout = 120_000
                socket.tcpNoDelay = true

                val out = BufferedOutputStream(socket.getOutputStream(), CHUNK_SIZE)
                val input = BufferedInputStream(socket.getInputStream(), CHUNK_SIZE)
                val session = ByteArray(16).also { SecureRandom().nextBytes(it) }

                sendFile(out, session, INDEX_INITIATOR_FILE, source.name, source, sourceSha)

                // 1. What the Windows side says it wrote to disk.
                val receipt = readFrame(input)
                if (receipt.fileIndex != FILE_INDEX_RECEIPT) {
                    throw IllegalStateException("expected a receipt, got file index ${receipt.fileIndex}")
                }
                val receiptJson = JSONObject(String(receipt.payload, Charsets.UTF_8))
                val remoteSha = receiptJson.optString("sha256")
                val sentOk = receiptJson.optBoolean("ok", false) &&
                    remoteSha.equals(sourceSha, ignoreCase = true)

                // 2. The file coming back, verified against its manifest.
                val manifest = readFrame(input)
                if (manifest.fileIndex != FILE_INDEX_MANIFEST) {
                    throw IllegalStateException("expected a manifest, got file index ${manifest.fileIndex}")
                }
                val manifestJson = JSONObject(String(manifest.payload, Charsets.UTF_8))
                val name = manifestJson.getString("name")
                val size = manifestJson.getLong("size")
                val expectedSha = manifestJson.getString("sha256")
                val target = File(cacheDir, "received-" + File(name).name)

                val digest = MessageDigest.getInstance("SHA-256")
                var written = 0L
                var expectedIndex = 0
                FileOutputStream(target).use { fileOut ->
                    while (written < size) {
                        val frame = readFrame(input)
                        if (frame.fileIndex != INDEX_RESPONDER_FILE) {
                            throw IllegalStateException("unexpected file index ${frame.fileIndex}")
                        }
                        if (frame.chunkIndex != expectedIndex) {
                            throw IllegalStateException("out of order chunk ${frame.chunkIndex}")
                        }
                        fileOut.write(frame.payload)
                        digest.update(frame.payload)
                        written += frame.payload.size
                        expectedIndex++
                    }
                }
                val actualSha = hex(digest.digest())
                val receivedOk = written == size && actualSha.equals(expectedSha, ignoreCase = true)

                val line = buildString {
                    append("FOUND $host:$port")
                    append(" - SENT ${mib(sourceSize)} ")
                    append(if (sentOk) "hash ok" else "hash MISMATCH")
                    append(" - RECEIVED ${mib(size)} ")
                    append(if (receivedOk) "hash ok" else "hash MISMATCH")
                    append(if (sentOk && receivedOk) " - HASHES MATCH" else " - HASHES DO NOT MATCH")
                }
                Log.i(TAG, line)
                setStatus(line)
                enableButton()
            }
        } catch (t: Throwable) {
            Log.e(TAG, "transfer failed", t)
            setStatus("FOUND but the transfer failed: ${t.javaClass.simpleName}: ${t.message}")
            enableButton()
        }
    }

    private class Frame(val fileIndex: Int, val chunkIndex: Int, val payload: ByteArray)

    private fun writeFrame(
        out: OutputStream,
        session: ByteArray,
        fileIndex: Int,
        chunkIndex: Int,
        payload: ByteArray,
    ) {
        val header = ByteBuffer.allocate(HEADER_LEN).order(ByteOrder.BIG_ENDIAN)
        header.put(session)
        header.putInt(fileIndex)
        header.putInt(chunkIndex)
        header.putInt(payload.size)
        header.put(MessageDigest.getInstance("SHA-256").digest(payload))
        out.write(header.array())
        out.write(payload)
    }

    private fun readFrame(input: InputStream): Frame {
        val header = ByteArray(HEADER_LEN)
        readFully(input, header)
        val buffer = ByteBuffer.wrap(header).order(ByteOrder.BIG_ENDIAN)
        buffer.position(16)
        val fileIndex = buffer.int
        val chunkIndex = buffer.int
        val length = buffer.int
        if (length < 0 || length > CHUNK_SIZE) {
            throw IllegalStateException("frame length $length is out of range")
        }
        val payload = ByteArray(length)
        readFully(input, payload)
        val expected = ByteArray(32)
        System.arraycopy(header, 28, expected, 0, 32)
        val actual = MessageDigest.getInstance("SHA-256").digest(payload)
        if (!actual.contentEquals(expected)) {
            throw IllegalStateException("chunk $chunkIndex of file $fileIndex: hash mismatch")
        }
        return Frame(fileIndex, chunkIndex, payload)
    }

    private fun readFully(input: InputStream, target: ByteArray) {
        var offset = 0
        while (offset < target.size) {
            val read = input.read(target, offset, target.size - offset)
            if (read < 0) throw EOFException("connection closed after $offset of ${target.size} bytes")
            offset += read
        }
    }

    private fun readUpTo(input: InputStream, buffer: ByteArray): Int {
        var offset = 0
        while (offset < buffer.size) {
            val read = input.read(buffer, offset, buffer.size - offset)
            if (read < 0) break
            offset += read
        }
        return offset
    }

    private fun sendFile(
        out: OutputStream,
        session: ByteArray,
        fileIndex: Int,
        name: String,
        source: File,
        sha: String,
    ) {
        val manifest = JSONObject()
            .put("name", name)
            .put("size", source.length())
            .put("sha256", sha)
            .toString()
            .toByteArray(Charsets.UTF_8)
        writeFrame(out, session, FILE_INDEX_MANIFEST, fileIndex, manifest)

        val buffer = ByteArray(CHUNK_SIZE)
        var index = 0
        FileInputStream(source).use { fileInput ->
            while (true) {
                val read = readUpTo(fileInput, buffer)
                if (read <= 0) break
                val chunk = if (read == buffer.size) buffer else buffer.copyOf(read)
                writeFrame(out, session, fileIndex, index, chunk)
                index++
            }
        }
        out.flush()
    }

    /** Writes SEND_BYTES of generated data and returns (sha256 hex, byte count). */
    private fun generateFile(target: File): Pair<String, Long> {
        val digest = MessageDigest.getInstance("SHA-256")
        var state = 0x2545F4914F6CDD1DL
        val buffer = ByteArray(CHUNK_SIZE)
        var written = 0L
        FileOutputStream(target).use { out ->
            while (written < SEND_BYTES) {
                val n = minOf(buffer.size.toLong(), SEND_BYTES - written).toInt()
                for (i in 0 until n) {
                    state = state xor (state shl 13)
                    state = state xor (state ushr 7)
                    state = state xor (state shl 17)
                    buffer[i] = (state and 0xff).toByte()
                }
                digest.update(buffer, 0, n)
                out.write(buffer, 0, n)
                written += n
            }
        }
        return hex(digest.digest()) to written
    }

    private fun hex(bytes: ByteArray): String {
        val out = StringBuilder(bytes.size * 2)
        for (byte in bytes) out.append(String.format(Locale.US, "%02x", byte))
        return out.toString()
    }

    private fun mib(bytes: Long): String =
        String.format(Locale.US, "%.1f MiB", bytes / (1024.0 * 1024.0))

    private fun setStatus(text: String) {
        ui.post { status.text = text }
    }

    private fun enableButton() {
        ui.post { button.isEnabled = true }
    }
}
