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
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.io.InputStream
import java.io.OutputStream
import java.net.InetSocketAddress
import java.net.Socket
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.Locale
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Barid spike, Android side.
 *
 * Discovery uses Android's NsdManager (the platform NSD API, which speaks mDNS
 * underneath) for the _barid._tcp service type. This app does not implement mDNS
 * itself. One button sends a 100 MiB file the app generates, receives a file back
 * over the same connection, and compares both SHA-256 values.
 *
 * The wire format lives in Wire.kt, which has no Android dependency so the JVM
 * tests can run it.
 */
class MainActivity : Activity() {

    private lateinit var status: TextView
    private lateinit var button: Button
    private val ui = Handler(Looper.getMainLooper())
    private val worker = Executors.newSingleThreadExecutor()
    private val busy = AtomicBoolean(false)
    private var nsdManager: NsdManager? = null
    private var discoveryListener: NsdManager.DiscoveryListener? = null

    private companion object {
        const val TAG = "BaridSpike"
        const val SERVICE_TYPE = "_barid._tcp"
        const val SEND_BYTES = 100L * 1024 * 1024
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
        // The worker is deliberately not shut down: if the activity is destroyed
        // mid-transfer the transfer carries on under the foreground service.
        super.onDestroy()
    }

    private fun start() {
        // One transfer at a time: NsdManager can deliver the same service more than
        // once, and two transfers would fight over the same socket and the same file.
        if (!busy.compareAndSet(false, true)) return
        button.isEnabled = false
        // A foreground service keeps the process alive when the screen goes off.
        TransferService.start(this)
        setStatus(getString(R.string.searching))
        discover()
    }

    private fun discover() {
        val nsd = nsdManager
        if (nsd == null) {
            finishWith("NOT FOUND - this device has no NSD service")
            return
        }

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
                finishWith("NOT FOUND - discovery could not start (NSD error $errorCode)")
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
            finishWith("NOT FOUND - discovery could not start: ${e.message}")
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
                finishWith(getString(R.string.not_found))
            }
        }, 20_000)
    }

    private fun resolve(info: NsdServiceInfo) {
        val nsd = nsdManager ?: return

        @Suppress("DEPRECATION")
        nsd.resolveService(info, object : NsdManager.ResolveListener {
            override fun onResolveFailed(serviceInfo: NsdServiceInfo, errorCode: Int) {
                finishWith("NOT FOUND - found the device but could not resolve it (NSD error $errorCode)")
            }

            override fun onServiceResolved(serviceInfo: NsdServiceInfo) {
                @Suppress("DEPRECATION")
                val host = serviceInfo.host?.hostAddress
                val txtPort = serviceInfo.attributes?.get("port")
                    ?.let { String(it, Charsets.US_ASCII) }
                    ?.toIntOrNull()
                val port = txtPort ?: serviceInfo.port
                if (host == null) {
                    finishWith("NOT FOUND - the device resolved without an address")
                    return
                }
                Log.i(TAG, "resolved $host:$port (SRV port ${serviceInfo.port})")
                setStatus("found $host:$port - starting")
                worker.execute { runTransfer(host, port) }
            }
        })
    }

    private fun runTransfer(host: String, port: Int) {
        var phase = "starting"
        var receivedTarget: File? = null
        try {
            phase = "reading the 100 MiB file"
            val source = File(cacheDir, "barid-send.bin")
            val startedGenerating = System.currentTimeMillis()
            // The content is deterministic, so a file left from an earlier attempt is
            // the same file: hash it instead of generating 100 MiB again.
            val (sourceSha, sourceSize) = if (source.length() == SEND_BYTES) {
                hashFile(source) { done, total ->
                    if (done == total || done % (total / 10) < Wire.CHUNK_SIZE) {
                        progress(host, port, "hashing", done, total, startedGenerating)
                    }
                }
            } else {
                generateFile(source) { done, total ->
                    if (done == total || done % (total / 10) < Wire.CHUNK_SIZE) {
                        progress(host, port, "generating", done, total, startedGenerating)
                    }
                }
            }
            Log.i(TAG, "source ${source.length()} bytes sha256=$sourceSha")

            var finalLine: String? = null
            // One retry, and only for the case where the receiver says the finished
            // file does not hash: then it starts again from zero rather than resuming.
            for (attempt in 1..2) {
                var restart = false
                phase = "connecting to $host:$port"
                Socket().use { socket ->
                    // A 130 Mbps link at a 279 ms round trip needs about 4.5 MB in flight
                    // to be bandwidth-bound rather than window-bound, so ask for that order
                    // of magnitude. What the kernel grants is logged after connect.
                    socket.sendBufferSize = 4 * 1024 * 1024
                    socket.receiveBufferSize = 4 * 1024 * 1024
                    socket.connect(InetSocketAddress(host, port), 10_000)
                    // Per read, not per transfer: any byte that arrives resets it, so a
                    // slow link that keeps moving never trips it.
                    socket.soTimeout = 600_000
                    socket.tcpNoDelay = true
                    socket.keepAlive = true
                    Log.i(TAG, "connected to $host:$port from ${socket.localAddress}")
                    // What the OS actually granted, which is not always what was asked for.
                    Log.i(
                        TAG,
                        "socket buffers: send=${socket.sendBufferSize} receive=${socket.receiveBufferSize} " +
                            "nodelay=${socket.tcpNoDelay}",
                    )

                    val out = BufferedOutputStream(socket.getOutputStream(), Wire.CHUNK_SIZE)
                    val input = BufferedInputStream(socket.getInputStream(), Wire.CHUNK_SIZE)
                    val session = ByteArray(16).also { SecureRandom().nextBytes(it) }

                    // The granted numbers travel to the laptop inside the manifest, so one
                    // screen shows both ends and nobody has to read logcat to see this side.
                    val socketFacts = JSONObject()
                        .put("send_buffer", socket.sendBufferSize)
                        .put("receive_buffer", socket.receiveBufferSize)
                        .put("nodelay", socket.tcpNoDelay)

                    // Ask what the other side already holds for this file identity before
                    // sending anything, so an interrupted transfer continues.
                    phase = "asking where to resume"
                    Wire.writeFrame(
                        out,
                        session,
                        Wire.FILE_INDEX_RESUME,
                        Wire.INDEX_INITIATOR_FILE,
                        JSONObject()
                            .put("sha256", sourceSha)
                            .put("size", sourceSize)
                            .put("name", source.name)
                            .toString()
                            .toByteArray(Charsets.UTF_8),
                    )
                    out.flush()
                    val answer = Wire.readFrame(input)
                    val offered = if (answer.fileIndex == Wire.FILE_INDEX_RESUME) {
                        JSONObject(String(answer.payload, Charsets.UTF_8)).optLong("offset", 0L)
                    } else {
                        0L
                    }
                    val resumeFrom = if (attempt == 1) {
                        (offered / Wire.CHUNK_SIZE * Wire.CHUNK_SIZE).coerceIn(0L, sourceSize)
                    } else {
                        0L
                    }
                    Log.i(TAG, "resume: the other side holds $offered bytes, starting at $resumeFrom")

                    phase = "sending the manifest"
                    val sendTiming = sendFile(
                        out, session, Wire.INDEX_INITIATOR_FILE, source.name, source, sourceSha,
                        socketFacts, resumeFrom,
                    ) { done, total, started ->
                        progress(host, port, "sending", done, total, started, resumeFrom)
                    }

                    phase = "waiting for the receipt"
                    val receipt = Wire.readFrame(input)
                    if (receipt.fileIndex != Wire.FILE_INDEX_RECEIPT) {
                        throw IllegalStateException("expected a receipt, got file index ${receipt.fileIndex}")
                    }
                    val receiptJson = JSONObject(String(receipt.payload, Charsets.UTF_8))
                    val remoteSha = receiptJson.optString("sha256")
                    val sentOk = receiptJson.optBoolean("ok", false) &&
                        remoteSha.equals(sourceSha, ignoreCase = true)
                    Log.i(TAG, "receipt says $receiptJson")
                    if (!sentOk) {
                        if (attempt == 1) {
                            Log.i(TAG, "the other side rejected the file, restarting from zero")
                            setStatus("hash mismatch at the other end - restarting from zero")
                            restart = true
                            return@use
                        }
                        throw IllegalStateException("the other side rejected the file twice")
                    }

                    // The reply file gets the same treatment as our own: a receipt,
                    // and one in-run retry if its hash does not match, so a bad reply
                    // no longer costs the whole 100 MiB again on the next attempt.
                    var replyOk = false
                    var replySize = 0L
                    var replyResumedFrom = 0L
                    for (replyAttempt in 1..2) {
                        phase = "waiting for the reply manifest"
                        var next = Wire.readFrame(input)
                        // The other side may ask us the same question before it sends.
                        if (next.fileIndex == Wire.FILE_INDEX_RESUME) {
                            val asked = JSONObject(String(next.payload, Charsets.UTF_8))
                            val askedName = asked.optString("name")
                            val askedSize = asked.optLong("size", 0L)
                            val askedSha = asked.optString("sha256")
                            val askedIdentity = identityFor(askedSha, askedName, askedSize)
                            val have = partialOffset(askedIdentity).coerceAtMost(askedSize)
                            Wire.writeFrame(
                                out,
                                session,
                                Wire.FILE_INDEX_RESUME,
                                Wire.INDEX_RESPONDER_FILE,
                                JSONObject()
                                    .put("identity", askedIdentity)
                                    .put("offset", have)
                                    .put("size", askedSize)
                                    .put("name", askedName)
                                    .toString()
                                    .toByteArray(Charsets.UTF_8),
                            )
                            out.flush()
                            next = Wire.readFrame(input)
                        }
                        if (next.fileIndex != Wire.FILE_INDEX_MANIFEST) {
                            throw IllegalStateException("expected the reply manifest, got file index ${next.fileIndex}")
                        }
                        val manifestJson = JSONObject(String(next.payload, Charsets.UTF_8))
                        val name = manifestJson.getString("name")
                        val size = manifestJson.getLong("size")
                        val expectedSha = manifestJson.getString("sha256")
                        val identity = identityFor(expectedSha, name, size)
                        val held = partialOffset(identity).coerceAtMost(size)
                        // Our partial store is the authority; a manifest that disagrees
                        // with it means the two sides disagree about the offset.
                        val claimed = manifestJson.optLong("offset", 0L)
                        if (claimed != held) {
                            throw IllegalStateException("the sender resumes at $claimed but we hold $held")
                        }
                        val target = File(cacheDir, "received-" + File(name).name)
                        Log.i(TAG, "incoming $name $size bytes sha256=$expectedSha, we hold $held")

                        phase = "receiving the file back"
                        val partial = partialFile(identity)
                        partial.parentFile?.mkdirs()
                        var written = held
                        var expectedIndex = (held / Wire.CHUNK_SIZE).toInt()
                        val startedReceiving = System.currentTimeMillis()
                        try {
                            java.io.RandomAccessFile(partial, "rw").use { fileOut ->
                                fileOut.setLength(held)
                                fileOut.seek(held)
                                while (written < size) {
                                    val frame = Wire.readFrame(input)
                                    if (frame.fileIndex != Wire.INDEX_RESPONDER_FILE) {
                                        throw IllegalStateException("unexpected file index ${frame.fileIndex}")
                                    }
                                    if (frame.chunkIndex != expectedIndex) {
                                        throw IllegalStateException("out of order chunk ${frame.chunkIndex}")
                                    }
                                    // An empty data frame would let a peer hold this loop
                                    // without moving the file forward; the Windows side
                                    // rejects it too.
                                    if (frame.payload.isEmpty()) {
                                        throw IllegalStateException("empty data frame")
                                    }
                                    fileOut.write(frame.payload)
                                    written += frame.payload.size
                                    expectedIndex++
                                    if (written == size || written % (size / 10) < Wire.CHUNK_SIZE) {
                                        writePartialMeta(identity, written)
                                        progress(host, port, "receiving", written, size, startedReceiving, held)
                                    }
                                }
                            }
                        } finally {
                            // Whatever happened, record how far we got, so the next
                            // attempt resumes here instead of at the last tenth.
                            writePartialMeta(identity, written)
                        }
                        // The hash covers the whole file on disk, prefix included.
                        val actualSha = hashFile(partial).first
                        val thisOk = written == size && actualSha.equals(expectedSha, ignoreCase = true)
                        replyOk = thisOk
                        replySize = size
                        replyResumedFrom = held
                        if (thisOk) {
                            if (target.exists()) target.delete()
                            if (partial.renameTo(target)) {
                                deletePartialMeta(identity)
                                receivedTarget = target
                            } else {
                                throw IllegalStateException("could not move the finished file into place")
                            }
                        } else {
                            // Never present a file that does not hash, and say so, so the
                            // other side can send it again in this run.
                            partial.delete()
                            deletePartialMeta(identity)
                            receivedTarget = null
                            Log.i(TAG, "the reply file did not hash, telling the other side")
                        }

                        // The receipt the Windows side waits for, the same frame our own
                        // file gets. Symmetric: either direction can retry mid-run.
                        Wire.writeFrame(
                            out,
                            session,
                            Wire.FILE_INDEX_RECEIPT,
                            Wire.INDEX_RESPONDER_FILE,
                            JSONObject()
                                .put("ok", thisOk)
                                .put("size", size)
                                .put("sha256", actualSha)
                                .put("resumed_from", held)
                                .put("restart", !thisOk)
                                .toString()
                                .toByteArray(Charsets.UTF_8),
                        )
                        out.flush()
                        if (thisOk || replyAttempt == 2) break
                        Log.i(TAG, "the reply file will be sent again")
                    }
                    val size = replySize
                    val receivedOk = replyOk

                    val line = buildString {
                        append("FOUND $host:$port")
                        if (resumeFrom > 0) {
                            append(
                                String.format(
                                    Locale.US,
                                    " - RESUMED from %s (%d%%)",
                                    mib(resumeFrom),
                                    resumeFrom * 100 / sourceSize.coerceAtLeast(1),
                                )
                            )
                        }
                        append(" - SENT ${mib(sourceSize)} ")
                        append(if (sentOk) "hash ok" else "hash MISMATCH")
                        append(" - RECEIVED ${mib(size)} ")
                        append(if (receivedOk) "hash ok" else "hash MISMATCH")
                        if (replyResumedFrom > 0) {
                            append(String.format(Locale.US, " (resumed from %s)", mib(replyResumedFrom)))
                        }
                        append(if (sentOk && receivedOk) " - HASHES MATCH" else " - HASHES DO NOT MATCH")
                        append(
                            String.format(
                                Locale.US,
                                " - send blocked %.1fs of %.1fs",
                                sendTiming.first / 1e9,
                                sendTiming.second / 1e9,
                            )
                        )
                    }
                    Log.i(TAG, line)
                    finalLine = line
                }
                if (!restart) break
            }
            setStatus(finalLine ?: "finished")
            finishOk()
        } catch (t: Throwable) {
            // A half-received file must not be left behind looking like a real one.
            receivedTarget?.delete()
            Log.e(TAG, "transfer failed while $phase", t)
            finishWith("FOUND $host:$port - failed while $phase: ${t.javaClass.simpleName}: ${t.message}")
        }
    }

    /** Returns (nanoseconds blocked inside socket writes, nanoseconds the whole send took). */
    private fun sendFile(
        out: OutputStream,
        session: ByteArray,
        fileIndex: Int,
        name: String,
        source: File,
        sha: String,
        socketFacts: JSONObject,
        resumeFrom: Long,
        onProgress: (Long, Long, Long) -> Unit,
    ): Pair<Long, Long> {
        val sendStarted = System.nanoTime()
        var blockedNanos = 0L
        val manifest = JSONObject()
            .put("name", name)
            .put("size", source.length())
            .put("sha256", sha)
            .put("socket", socketFacts)
            .put("offset", resumeFrom)
            .toString()
            .toByteArray(Charsets.UTF_8)
        Wire.writeFrame(out, session, Wire.FILE_INDEX_MANIFEST, fileIndex, manifest)
        out.flush()

        val total = source.length()
        val buffer = ByteArray(Wire.CHUNK_SIZE)
        val started = System.currentTimeMillis()
        var sent = resumeFrom
        var index = (resumeFrom / Wire.CHUNK_SIZE).toInt()
        FileInputStream(source).use { fileInput ->
            var toSkip = resumeFrom
            while (toSkip > 0) {
                val skipped = fileInput.skip(toSkip)
                if (skipped <= 0) throw IllegalStateException("could not skip to the resume point")
                toSkip -= skipped
            }
            while (true) {
                var offset = 0
                while (offset < buffer.size) {
                    val read = fileInput.read(buffer, offset, buffer.size - offset)
                    if (read < 0) break
                    offset += read
                }
                if (offset <= 0) break
                val chunk = if (offset == buffer.size) buffer else buffer.copyOf(offset)
                val writeStarted = System.nanoTime()
                Wire.writeFrame(out, session, fileIndex, index, chunk)
                blockedNanos += System.nanoTime() - writeStarted
                sent += offset
                index++
                if (sent == total || sent % (total / 10) < Wire.CHUNK_SIZE) {
                    onProgress(sent, total, started)
                }
            }
        }
        val flushStarted = System.nanoTime()
        out.flush()
        blockedNanos += System.nanoTime() - flushStarted
        Log.i(TAG, String.format(Locale.US,
            "send: %.1fs wall, %.1fs blocked in socket writes, resumed from %d",
            (System.nanoTime() - sendStarted) / 1e9, blockedNanos / 1e9, resumeFrom))
        return blockedNanos to (System.nanoTime() - sendStarted)
    }

    /** Content hash plus size, so a rename does not lose the partial file. */
    private fun identityFor(sha256: String, name: String, size: Long): String {
        if (sha256.isNotBlank()) return sha256.lowercase() + "-" + size
        val digest = MessageDigest.getInstance("SHA-256").digest(name.toByteArray(Charsets.UTF_8))
        return "name-" + Wire.hex(digest).substring(0, 32) + "-" + size
    }

    // filesDir, not cacheDir: the system may clear the cache under storage pressure,
    // and a partial that disappears is a transfer that starts over.
    private fun partialFile(identity: String): File = File(File(filesDir, ".barid-partial"), "$identity.part")

    private fun partialMeta(identity: String): File = File(File(filesDir, ".barid-partial"), "$identity.json")

    /** Whole chunks of this file we already hold, from the file and its metadata. */
    private fun partialOffset(identity: String): Long {
        val onDisk = partialFile(identity).length()
        val recorded = try {
            JSONObject(partialMeta(identity).readText()).optLong("bytes", 0L)
        } catch (t: Throwable) {
            0L
        }
        val held = minOf(onDisk, recorded)
        return held / Wire.CHUNK_SIZE * Wire.CHUNK_SIZE
    }

    private fun writePartialMeta(identity: String, bytes: Long) {
        try {
            val meta = partialMeta(identity)
            meta.parentFile?.mkdirs()
            meta.writeText(JSONObject().put("bytes", bytes).toString())
        } catch (t: Throwable) {
            Log.w(TAG, "could not record the partial's length", t)
        }
    }

    private fun deletePartialMeta(identity: String) {
        partialMeta(identity).delete()
    }

    private fun hashFile(file: File, onProgress: (Long, Long) -> Unit = { _, _ -> }): Pair<String, Long> {
        val digest = MessageDigest.getInstance("SHA-256")
        val total = file.length()
        val buffer = ByteArray(Wire.CHUNK_SIZE)
        var read = 0L
        FileInputStream(file).use { input ->
            while (true) {
                val n = input.read(buffer)
                if (n < 0) break
                digest.update(buffer, 0, n)
                read += n
                onProgress(read, total)
            }
        }
        return Wire.hex(digest.digest()) to read
    }

    /** Writes SEND_BYTES of generated data and returns (sha256 hex, byte count). */
    private fun generateFile(target: File, onProgress: (Long, Long) -> Unit): Pair<String, Long> {
        val digest = MessageDigest.getInstance("SHA-256")
        var state = 0x2545F4914F6CDD1DL
        val buffer = ByteArray(Wire.CHUNK_SIZE)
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
                onProgress(written, SEND_BYTES)
            }
        }
        return Wire.hex(digest.digest()) to written
    }

    private fun progress(
        host: String,
        port: Int,
        label: String,
        done: Long,
        total: Long,
        startedAt: Long,
        resumedFrom: Long = 0L,
    ) {
        val percent = if (total > 0) done * 100 / total else 0
        val seconds = (System.currentTimeMillis() - startedAt) / 1000.0
        val moved = (done - resumedFrom).coerceAtLeast(0)
        val rate = if (seconds > 0.2) moved / (1024.0 * 1024.0) / seconds else 0.0
        val resumed = if (resumedFrom > 0 && total > 0) {
            String.format(Locale.US, ", resumed from %s (%d%%)", mib(resumedFrom), resumedFrom * 100 / total)
        } else {
            ""
        }
        setStatus(
            String.format(
                Locale.US,
                "FOUND %s:%d - %s %d%% (%s of %s, %.1f MiB/s%s)",
                host, port, label, percent, mib(done), mib(total), rate, resumed,
            )
        )
    }

    private fun mib(bytes: Long): String =
        String.format(Locale.US, "%.1f MiB", bytes / (1024.0 * 1024.0))

    private fun setStatus(text: String) {
        ui.post { status.text = text }
        TransferService.updateText(text)
    }

    private fun finishWith(text: String) {
        setStatus(text)
        finishOk()
    }

    private fun finishOk() {
        busy.set(false)
        TransferService.stop(this)
        ui.post { button.isEnabled = true }
    }
}
