package com.barid.spike

import org.json.JSONObject
import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.File
import java.io.FileInputStream
import java.io.InputStream
import java.io.OutputStream
import java.io.RandomAccessFile
import java.net.Socket
import java.security.MessageDigest
import java.security.SecureRandom

/**
 * The transfer itself: one file in one direction over one socket, with resume,
 * whole-file verification and a bounded in-run retry.
 *
 * No Android types here on purpose, so the JVM tests run both ends against each
 * other over a loopback socket. The app puts discovery, a foreground service and
 * the screens on top of this.
 */
object Transfer {

    /** One retry, and only after the other side says the finished file did not hash. */
    const val MAX_ATTEMPTS = 2

    data class SendResult(
        val ok: Boolean,
        val bytes: Long,
        val resumedFrom: Long,
        val blockedNanos: Long,
        val elapsedNanos: Long,
        val attempts: Int,
    )

    data class ReceiveResult(
        val ok: Boolean,
        val name: String,
        val size: Long,
        val resumedFrom: Long,
        val file: File?,
        val reason: String,
    )

    /** Where unfinished transfers live. Two files per identity, bytes and a length. */
    class PartialStore(private val dir: File) {

        /** Content hash plus size, so a rename does not lose the partial. */
        fun identity(sha256: String, name: String, size: Long): String {
            if (sha256.isNotBlank()) return sha256.lowercase() + "-" + size
            val digest = MessageDigest.getInstance("SHA-256").digest(name.toByteArray(Charsets.UTF_8))
            return "name-" + Wire.hex(digest).substring(0, 32) + "-" + size
        }

        fun part(identity: String): File = File(dir, "$identity.part")

        fun meta(identity: String): File = File(dir, "$identity.json")

        /** Whole chunks of this file already on disk, from the file and its metadata. */
        fun offset(identity: String): Long {
            val onDisk = part(identity).length()
            val recorded = try {
                JSONObject(meta(identity).readText()).optLong("bytes", 0L)
            } catch (t: Throwable) {
                0L
            }
            val held = minOf(onDisk, recorded)
            return held / Wire.CHUNK_SIZE * Wire.CHUNK_SIZE
        }

        fun record(identity: String, bytes: Long) {
            try {
                val file = meta(identity)
                file.parentFile?.mkdirs()
                file.writeText(JSONObject().put("bytes", bytes).toString())
            } catch (t: Throwable) {
                // A missing length only costs a resume point, never correctness.
            }
        }

        fun clear(identity: String) {
            part(identity).delete()
            meta(identity).delete()
        }

        fun prepare(identity: String): File {
            val file = part(identity)
            file.parentFile?.mkdirs()
            return file
        }
    }

    fun sha256(file: File, onProgress: (Long, Long) -> Unit = { _, _ -> }): String {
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
        return Wire.hex(digest.digest())
    }

    /**
     * Sends one file. `connect` is called once per attempt so a retry gets a fresh
     * connection: after a rejected file the other side has thrown its copy away.
     */
    fun send(
        connect: () -> Socket,
        file: File,
        name: String,
        sha: String,
        onProgress: (done: Long, total: Long, resumedFrom: Long) -> Unit = { _, _, _ -> },
    ): SendResult {
        var blocked = 0L
        var elapsed = 0L
        var resumedFrom = 0L
        var attempt = 0
        var ok = false
        while (attempt < MAX_ATTEMPTS) {
            attempt++
            connect().use { socket ->
                socket.tcpNoDelay = true
                socket.soTimeout = 600_000 // per read: any byte that arrives resets it
                val out = BufferedOutputStream(socket.getOutputStream(), Wire.CHUNK_SIZE)
                val input = BufferedInputStream(socket.getInputStream(), Wire.CHUNK_SIZE)
                val session = ByteArray(16).also { SecureRandom().nextBytes(it) }

                val offset = if (attempt == 1) {
                    askResume(out, input, session, name, file.length(), sha)
                } else {
                    0L
                }
                resumedFrom = offset
                val facts = socketFacts(socket)
                val (blockedThis, elapsedThis) = sendOnce(
                    out, session, file, name, sha, offset, facts, onProgress,
                )
                blocked += blockedThis
                elapsed += elapsedThis

                val receipt = Wire.readFrame(input)
                if (receipt.fileIndex != Wire.FILE_INDEX_RECEIPT) {
                    throw IllegalStateException("expected a receipt, got file index ${receipt.fileIndex}")
                }
                val json = JSONObject(String(receipt.payload, Charsets.UTF_8))
                ok = json.optBoolean("ok", false) && json.optString("sha256").equals(sha, ignoreCase = true)
            }
            if (ok) break
        }
        return SendResult(ok, file.length(), resumedFrom, blocked, elapsed, attempt)
    }

    /**
     * Receives one file over an accepted socket, into `partials` while it is
     * unfinished and into `outDir` once its whole-file hash matches.
     */
    fun receive(
        socket: Socket,
        partials: PartialStore,
        outDir: File,
        onState: (String) -> Unit = {},
        onProgress: (done: Long, total: Long, resumedFrom: Long) -> Unit = { _, _, _ -> },
    ): ReceiveResult {
        socket.tcpNoDelay = true
        socket.soTimeout = 600_000
        val input = BufferedInputStream(socket.getInputStream(), Wire.CHUNK_SIZE)
        val out = BufferedOutputStream(socket.getOutputStream(), Wire.CHUNK_SIZE)
        val session = ByteArray(16)

        // A sender that supports resume asks before it sends anything.
        var frame = Wire.readFrame(input)
        if (frame.fileIndex == Wire.FILE_INDEX_RESUME) {
            System.arraycopy(frame.session, 0, session, 0, 16)
            val asked = JSONObject(String(frame.payload, Charsets.UTF_8))
            val askedName = asked.optString("name")
            val askedSize = asked.optLong("size", 0L)
            val askedSha = asked.optString("sha256")
            val askedIdentity = partials.identity(askedSha, askedName, askedSize)
            val held = partials.offset(askedIdentity).coerceAtMost(askedSize)
            Wire.writeFrame(
                out,
                session,
                Wire.FILE_INDEX_RESUME,
                Wire.INDEX_INITIATOR_FILE,
                JSONObject()
                    .put("identity", askedIdentity)
                    .put("offset", held)
                    .put("size", askedSize)
                    .put("name", askedName)
                    .toString()
                    .toByteArray(Charsets.UTF_8),
            )
            out.flush()
            frame = Wire.readFrame(input)
        } else {
            System.arraycopy(frame.session, 0, session, 0, 16)
        }

        if (frame.fileIndex != Wire.FILE_INDEX_MANIFEST) {
            return ReceiveResult(false, "", 0, 0, null, "expected a manifest, got file index ${frame.fileIndex}")
        }
        val manifest = JSONObject(String(frame.payload, Charsets.UTF_8))
        val name = File(manifest.getString("name")).name
        val size = manifest.getLong("size")
        val expectedSha = manifest.getString("sha256").lowercase()
        if (name.isBlank() || name == "." || name == "..") {
            return ReceiveResult(false, "", size, 0, null, "the sender named a file with no usable name")
        }

        val identity = partials.identity(expectedSha, name, size)
        val held = partials.offset(identity).coerceAtMost(size)
        val claimed = manifest.optLong("offset", 0L)
        if (claimed != held) {
            return ReceiveResult(false, name, size, held, null, "the sender resumes at $claimed but we hold $held")
        }

        onState(if (held > 0) "receiving" else "receiving")
        val part = partials.prepare(identity)
        var written = held
        var expectedIndex = (held / Wire.CHUNK_SIZE).toInt()
        try {
            RandomAccessFile(part, "rw").use { file ->
                file.setLength(held)
                file.seek(held)
                while (written < size) {
                    val chunk = Wire.readFrame(input)
                    if (chunk.fileIndex != Wire.INDEX_INITIATOR_FILE) {
                        return ReceiveResult(false, name, size, held, null, "unexpected file index ${chunk.fileIndex}")
                    }
                    if (chunk.chunkIndex != expectedIndex) {
                        return ReceiveResult(false, name, size, held, null, "out of order chunk ${chunk.chunkIndex}")
                    }
                    // An empty frame would let a peer hold this loop open without
                    // moving the file forward.
                    if (chunk.payload.isEmpty()) {
                        return ReceiveResult(false, name, size, held, null, "empty data frame")
                    }
                    file.write(chunk.payload)
                    written += chunk.payload.size
                    expectedIndex++
                    if (written == size || written % (size / 10).coerceAtLeast(1) < Wire.CHUNK_SIZE) {
                        partials.record(identity, written)
                        onProgress(written, size, held)
                    }
                }
            }
        } catch (t: Throwable) {
            // A drop is not a failure of the file: keep what arrived for next time.
            partials.record(identity, written)
            return ReceiveResult(false, name, size, held, null, "the connection ended at ${mib(written)} of ${mib(size)}")
        } finally {
            partials.record(identity, written)
        }

        onState("verifying")
        val actual = sha256(part)
        if (actual != expectedSha) {
            partials.clear(identity)
            sendReceipt(out, session, false, size, actual, held)
            return ReceiveResult(false, name, size, held, null, "the file did not match its hash and was discarded")
        }

        outDir.mkdirs()
        val target = File(outDir, name)
        if (target.exists()) target.delete()
        if (!part.renameTo(target)) {
            partials.clear(identity)
            sendReceipt(out, session, false, size, actual, held)
            return ReceiveResult(false, name, size, held, null, "could not move the finished file into place")
        }
        partials.clear(identity)
        sendReceipt(out, session, true, size, actual, held)
        return ReceiveResult(true, name, size, held, target, "")
    }

    private fun sendReceipt(
        out: OutputStream,
        session: ByteArray,
        ok: Boolean,
        size: Long,
        sha: String,
        resumedFrom: Long,
    ) {
        Wire.writeFrame(
            out,
            session,
            Wire.FILE_INDEX_RECEIPT,
            Wire.INDEX_INITIATOR_FILE,
            JSONObject()
                .put("ok", ok)
                .put("size", size)
                .put("sha256", sha)
                .put("resumed_from", resumedFrom)
                .put("restart", !ok)
                .toString()
                .toByteArray(Charsets.UTF_8),
        )
        out.flush()
    }

    private fun askResume(
        out: OutputStream,
        input: InputStream,
        session: ByteArray,
        name: String,
        size: Long,
        sha: String,
    ): Long {
        Wire.writeFrame(
            out,
            session,
            Wire.FILE_INDEX_RESUME,
            Wire.INDEX_INITIATOR_FILE,
            JSONObject().put("sha256", sha).put("size", size).put("name", name).toString()
                .toByteArray(Charsets.UTF_8),
        )
        out.flush()
        val answer = Wire.readFrame(input)
        if (answer.fileIndex != Wire.FILE_INDEX_RESUME) return 0L
        val offered = JSONObject(String(answer.payload, Charsets.UTF_8)).optLong("offset", 0L)
        return (offered / Wire.CHUNK_SIZE * Wire.CHUNK_SIZE).coerceIn(0L, size)
    }

    /** Returns (nanoseconds blocked inside socket writes, nanoseconds the send took). */
    private fun sendOnce(
        out: OutputStream,
        session: ByteArray,
        file: File,
        name: String,
        sha: String,
        resumeFrom: Long,
        socketFacts: JSONObject,
        onProgress: (Long, Long, Long) -> Unit,
    ): Pair<Long, Long> {
        val started = System.nanoTime()
        var blocked = 0L
        val manifest = JSONObject()
            .put("name", name)
            .put("size", file.length())
            .put("sha256", sha)
            .put("offset", resumeFrom)
            .put("socket", socketFacts)
            .toString()
            .toByteArray(Charsets.UTF_8)
        Wire.writeFrame(out, session, Wire.FILE_INDEX_MANIFEST, Wire.INDEX_INITIATOR_FILE, manifest)
        out.flush()

        val total = file.length()
        val buffer = ByteArray(Wire.CHUNK_SIZE)
        var sent = resumeFrom
        var index = (resumeFrom / Wire.CHUNK_SIZE).toInt()
        FileInputStream(file).use { fileInput ->
            var toSkip = resumeFrom
            while (toSkip > 0) {
                val skipped = fileInput.skip(toSkip)
                if (skipped <= 0) throw IllegalStateException("could not skip to the resume point")
                toSkip -= skipped
            }
            while (true) {
                var filled = 0
                while (filled < buffer.size) {
                    val read = fileInput.read(buffer, filled, buffer.size - filled)
                    if (read < 0) break
                    filled += read
                }
                if (filled <= 0) break
                val chunk = if (filled == buffer.size) buffer else buffer.copyOf(filled)
                val writeStarted = System.nanoTime()
                Wire.writeFrame(out, session, Wire.INDEX_INITIATOR_FILE, index, chunk)
                blocked += System.nanoTime() - writeStarted
                sent += filled
                index++
                if (sent == total || sent % (total / 10).coerceAtLeast(1) < Wire.CHUNK_SIZE) {
                    onProgress(sent, total, resumeFrom)
                }
            }
        }
        val flushStarted = System.nanoTime()
        out.flush()
        blocked += System.nanoTime() - flushStarted
        return blocked to (System.nanoTime() - started)
    }

    private fun socketFacts(socket: Socket): JSONObject = JSONObject()
        .put("send_buffer", socket.sendBufferSize)
        .put("receive_buffer", socket.receiveBufferSize)
        .put("nodelay", socket.tcpNoDelay)

    fun mib(bytes: Long): String = String.format(java.util.Locale.US, "%.1f MiB", bytes / (1024.0 * 1024.0))
}
