package com.barid.spike

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.net.InetSocketAddress
import java.net.Socket
import java.security.MessageDigest
import java.util.concurrent.TimeUnit
import java.util.regex.Pattern

/**
 * The cross-implementation check: this Kotlin client, using the same Wire code the
 * phone runs, talks to the real Rust receiver over a socket. CI sets BARID_RECEIVER
 * to the built binary; without it the test is skipped so a plain local run still works.
 */
class WireInteropTest {

    @Test
    fun theKotlinClientAndTheRustReceiverAgree() {
        val binary = System.getenv("BARID_RECEIVER")
        if (binary.isNullOrBlank()) {
            // CI sets BARID_REQUIRE_INTEROP so a silent skip cannot pass for a green run.
            if (System.getenv("BARID_REQUIRE_INTEROP") == "1") {
                throw IllegalStateException(
                    "BARID_REQUIRE_INTEROP is set but BARID_RECEIVER is not, so this test would have been skipped",
                )
            }
            assumeTrue("BARID_RECEIVER is not set: no receiver to test against", false)
            return
        }
        val exe = File(binary)
        assertTrue("receiver not found at $binary", exe.isFile)

        val work = File(System.getProperty("java.io.tmpdir"), "barid-interop-" + System.nanoTime())
        work.mkdirs()
        val process = ProcessBuilder(exe.absolutePath, "--no-mdns", "--reply")
            .directory(work)
            .redirectErrorStream(true)
            .start()

        try {
            val port = readPort(process)
            val size = 2L * 1024 * 1024
            val source = File(work, "barid-send.bin")
            val sha = writeFile(source, size)

            Socket().use { socket ->
                socket.connect(InetSocketAddress("127.0.0.1", port), 10_000)
                socket.soTimeout = 60_000
                socket.tcpNoDelay = true
                val out = BufferedOutputStream(socket.getOutputStream(), Wire.CHUNK_SIZE)
                val input = BufferedInputStream(socket.getInputStream(), Wire.CHUNK_SIZE)
                val session = ByteArray(16) { it.toByte() }

                val manifest = JSONObject()
                    .put("name", source.name)
                    .put("size", source.length())
                    .put("sha256", sha)
                    .toString()
                    .toByteArray(Charsets.UTF_8)
                Wire.writeFrame(out, session, Wire.FILE_INDEX_MANIFEST, Wire.INDEX_INITIATOR_FILE, manifest)
                val buffer = ByteArray(Wire.CHUNK_SIZE)
                var index = 0
                FileInputStream(source).use { fileIn ->
                    while (true) {
                        var offset = 0
                        while (offset < buffer.size) {
                            val read = fileIn.read(buffer, offset, buffer.size - offset)
                            if (read < 0) break
                            offset += read
                        }
                        if (offset <= 0) break
                        val chunk = if (offset == buffer.size) buffer else buffer.copyOf(offset)
                        Wire.writeFrame(out, session, Wire.INDEX_INITIATOR_FILE, index, chunk)
                        index++
                    }
                }
                out.flush()

                val receipt = Wire.readFrame(input)
                assertEquals(Wire.FILE_INDEX_RECEIPT, receipt.fileIndex)
                val receiptJson = JSONObject(String(receipt.payload, Charsets.UTF_8))
                assertTrue("the receiver rejected the file", receiptJson.getBoolean("ok"))
                assertEquals("the receiver hashed different bytes", sha, receiptJson.getString("sha256"))

                // Before sending its own file the receiver asks what we already hold.
                var next = Wire.readFrame(input)
                if (next.fileIndex == Wire.FILE_INDEX_RESUME) {
                    val asked = JSONObject(String(next.payload, Charsets.UTF_8))
                    assertTrue("the receiver asked about a file with no size", asked.getLong("size") > 0)
                    Wire.writeFrame(
                        out,
                        session,
                        Wire.FILE_INDEX_RESUME,
                        Wire.INDEX_RESPONDER_FILE,
                        JSONObject().put("offset", 0L).put("size", asked.getLong("size")).toString()
                            .toByteArray(Charsets.UTF_8),
                    )
                    out.flush()
                    next = Wire.readFrame(input)
                }
                val replyManifest = next
                assertEquals(Wire.FILE_INDEX_MANIFEST, replyManifest.fileIndex)
                assertEquals(Wire.INDEX_RESPONDER_FILE, replyManifest.chunkIndex)
                val reply = JSONObject(String(replyManifest.payload, Charsets.UTF_8))
                val replySize = reply.getLong("size")
                assertEquals("a fresh transfer must not resume", 0L, reply.optLong("offset", 0L))
                val digest = MessageDigest.getInstance("SHA-256")
                var written = 0L
                var expectedIndex = 0
                while (written < replySize) {
                    val frame = Wire.readFrame(input)
                    assertEquals(Wire.INDEX_RESPONDER_FILE, frame.fileIndex)
                    assertEquals(expectedIndex, frame.chunkIndex)
                    digest.update(frame.payload)
                    written += frame.payload.size
                    expectedIndex++
                }
                assertEquals(replySize, written)
                val replyHash = Wire.hex(digest.digest())
                assertEquals(reply.getString("sha256"), replyHash)
                // The reply file gets a receipt now, the same frame the phone's own
                // file gets, so the Windows side knows it landed.
                sendReplyReceipt(out, session, true, replySize, replyHash, 0L)
            }
        } finally {
            process.destroy()
            if (!process.waitFor(10, TimeUnit.SECONDS)) process.destroyForcibly()
        }
    }

    @Test
    fun aDroppedTransferResumesAgainstTheRustReceiver() {
        val binary = System.getenv("BARID_RECEIVER")
        if (binary.isNullOrBlank()) {
            if (System.getenv("BARID_REQUIRE_INTEROP") == "1") {
                throw IllegalStateException(
                    "BARID_REQUIRE_INTEROP is set but BARID_RECEIVER is not, so this test would have been skipped",
                )
            }
            assumeTrue("BARID_RECEIVER is not set: no receiver to test against", false)
            return
        }
        val exe = File(binary)
        assertTrue("receiver not found at $binary", exe.isFile)

        val work = File(System.getProperty("java.io.tmpdir"), "barid-resume-" + System.nanoTime())
        work.mkdirs()
        val process = ProcessBuilder(exe.absolutePath, "--no-mdns", "--reply")
            .directory(work)
            .redirectErrorStream(true)
            .start()
        try {
            val port = readPort(process)
            val size = 3L * Wire.CHUNK_SIZE + 4096
            val source = File(work, "barid-resume-src.bin")
            val sha = writeFile(source, size)
            val session = ByteArray(16) { (it + 1).toByte() }

            // First attempt: the receiver holds nothing, so it says resume at zero.
            // Two chunks go out and then the link dies without a receipt.
            Socket().use { socket ->
                socket.connect(InetSocketAddress("127.0.0.1", port), 10_000)
                socket.soTimeout = 60_000
                socket.tcpNoDelay = true
                val out = BufferedOutputStream(socket.getOutputStream(), Wire.CHUNK_SIZE)
                val input = BufferedInputStream(socket.getInputStream(), Wire.CHUNK_SIZE)
                assertEquals("a fresh receiver must report zero", 0L, askResume(out, input, session, source, sha, size))
                sendManifest(out, session, source, sha, 0L)
                sendChunks(out, session, source, 0L, 2)
                out.flush()
            }

            val held = 2L * Wire.CHUNK_SIZE
            awaitPartial(work, sha, size, held)

            // Second attempt: same identity, so the receiver answers with what it kept.
            Socket().use { socket ->
                socket.connect(InetSocketAddress("127.0.0.1", port), 10_000)
                socket.soTimeout = 60_000
                socket.tcpNoDelay = true
                val out = BufferedOutputStream(socket.getOutputStream(), Wire.CHUNK_SIZE)
                val input = BufferedInputStream(socket.getInputStream(), Wire.CHUNK_SIZE)
                val offset = askResume(out, input, session, source, sha, size)
                assertEquals("the receiver did not report what it already held", held, offset)

                sendManifest(out, session, source, sha, offset)
                sendChunks(out, session, source, offset, null)
                out.flush()

                val receipt = Wire.readFrame(input)
                assertEquals(Wire.FILE_INDEX_RECEIPT, receipt.fileIndex)
                val receiptJson = JSONObject(String(receipt.payload, Charsets.UTF_8))
                assertTrue("the receiver rejected the resumed file: $receiptJson", receiptJson.getBoolean("ok"))
                assertEquals("the hash must cover the whole file", sha, receiptJson.getString("sha256"))
                assertEquals("the receipt must say where it resumed", held, receiptJson.getLong("resumed_from"))

                var next = Wire.readFrame(input)
                if (next.fileIndex == Wire.FILE_INDEX_RESUME) {
                    Wire.writeFrame(
                        out,
                        session,
                        Wire.FILE_INDEX_RESUME,
                        Wire.INDEX_RESPONDER_FILE,
                        JSONObject().put("offset", 0L).toString().toByteArray(Charsets.UTF_8),
                    )
                    out.flush()
                    next = Wire.readFrame(input)
                }
                assertEquals(Wire.FILE_INDEX_MANIFEST, next.fileIndex)
                val reply = JSONObject(String(next.payload, Charsets.UTF_8))
                val digest = MessageDigest.getInstance("SHA-256")
                var written = 0L
                while (written < reply.getLong("size")) {
                    val frame = Wire.readFrame(input)
                    digest.update(frame.payload)
                    written += frame.payload.size
                }
                assertEquals(reply.getLong("size"), written)
                sendReplyReceipt(out, session, true, written, Wire.hex(digest.digest()), 0L)
            }

            val landed = File(File(work, "barid-received"), source.name)
            assertTrue("the resumed file is not on disk", landed.isFile)
            assertEquals(size, landed.length())
            assertEquals(sha, sha256Of(landed))
            assertFalse(
                "the partial must be renamed away once the file is complete",
                File(File(File(work, "barid-received"), ".barid-partial"), "$sha-$size.part").exists(),
            )
        } finally {
            process.destroy()
            if (!process.waitFor(10, TimeUnit.SECONDS)) process.destroyForcibly()
        }
    }

    @Test
    fun aDroppedReplyFileResumesAgainstTheRustReceiver() {
        val binary = System.getenv("BARID_RECEIVER")
        if (binary.isNullOrBlank()) {
            if (System.getenv("BARID_REQUIRE_INTEROP") == "1") {
                throw IllegalStateException(
                    "BARID_REQUIRE_INTEROP is set but BARID_RECEIVER is not, so this test would have been skipped",
                )
            }
            assumeTrue("BARID_RECEIVER is not set: no receiver to test against", false)
            return
        }
        val exe = File(binary)
        assertTrue("receiver not found at $binary", exe.isFile)

        val work = File(System.getProperty("java.io.tmpdir"), "barid-reply-" + System.nanoTime())
        work.mkdirs()
        val process = ProcessBuilder(exe.absolutePath, "--no-mdns", "--reply")
            .directory(work)
            .redirectErrorStream(true)
            .start()
        try {
            val port = readPort(process)
            val size = 2L * 1024 * 1024
            val source = File(work, "barid-reply-src.bin")
            val sha = writeFile(source, size)
            val session = ByteArray(16) { (it + 3).toByte() }
            // What the phone has of the reply file, which is what resume is about.
            val partial = File(work, "reply.part")
            partial.delete()

            // First connection: the phone's file lands, then the reply file is cut
            // off after one chunk.
            Socket().use { socket ->
                socket.connect(InetSocketAddress("127.0.0.1", port), 10_000)
                socket.soTimeout = 60_000
                socket.tcpNoDelay = true
                val out = BufferedOutputStream(socket.getOutputStream(), Wire.CHUNK_SIZE)
                val input = BufferedInputStream(socket.getInputStream(), Wire.CHUNK_SIZE)
                assertEquals(0L, askResume(out, input, session, source, sha, size))
                sendManifest(out, session, source, sha, 0L)
                sendChunks(out, session, source, 0L, null)
                out.flush()
                val receipt = Wire.readFrame(input)
                assertEquals(Wire.FILE_INDEX_RECEIPT, receipt.fileIndex)

                val query = Wire.readFrame(input)
                assertEquals(Wire.FILE_INDEX_RESUME, query.fileIndex)
                answerResume(out, session, 0L)
                val manifest = Wire.readFrame(input)
                assertEquals(Wire.FILE_INDEX_MANIFEST, manifest.fileIndex)
                val first = Wire.readFrame(input)
                assertEquals(Wire.INDEX_RESPONDER_FILE, first.fileIndex)
                FileOutputStream(partial, false).use { it.write(first.payload) }
            }
            assertEquals("one chunk of the reply file should be on disk", Wire.CHUNK_SIZE.toLong(), partial.length())

            // Second connection: the reply file resumes from what we kept, and its
            // receipt tells the Windows side the file is good.
            Socket().use { socket ->
                socket.connect(InetSocketAddress("127.0.0.1", port), 10_000)
                socket.soTimeout = 60_000
                socket.tcpNoDelay = true
                val out = BufferedOutputStream(socket.getOutputStream(), Wire.CHUNK_SIZE)
                val input = BufferedInputStream(socket.getInputStream(), Wire.CHUNK_SIZE)
                // The phone's own file was completed last time, so it starts at zero.
                assertEquals(0L, askResume(out, input, session, source, sha, size))
                sendManifest(out, session, source, sha, 0L)
                sendChunks(out, session, source, 0L, null)
                out.flush()
                val receipt = Wire.readFrame(input)
                assertEquals(Wire.FILE_INDEX_RECEIPT, receipt.fileIndex)
                assertTrue(
                    "the receiver rejected the phone's file: " + String(receipt.payload, Charsets.UTF_8),
                    JSONObject(String(receipt.payload, Charsets.UTF_8)).getBoolean("ok"),
                )

                val query = Wire.readFrame(input)
                assertEquals(Wire.FILE_INDEX_RESUME, query.fileIndex)
                answerResume(out, session, partial.length())
                val manifest = Wire.readFrame(input)
                assertEquals(Wire.FILE_INDEX_MANIFEST, manifest.fileIndex)
                val reply = JSONObject(String(manifest.payload, Charsets.UTF_8))
                assertEquals("the reply must resume where we stopped", partial.length(), reply.getLong("offset"))

                val digest = MessageDigest.getInstance("SHA-256")
                FileInputStream(partial).use { existing ->
                    val buffer = ByteArray(Wire.CHUNK_SIZE)
                    while (true) {
                        val n = existing.read(buffer)
                        if (n < 0) break
                        digest.update(buffer, 0, n)
                    }
                }
                var written = partial.length()
                val replySize = reply.getLong("size")
                val expectedIndex = (partial.length() / Wire.CHUNK_SIZE).toInt()
                var index = expectedIndex
                while (written < replySize) {
                    val frame = Wire.readFrame(input)
                    assertEquals(Wire.INDEX_RESPONDER_FILE, frame.fileIndex)
                    assertEquals("the reply must continue where it stopped", index, frame.chunkIndex)
                    digest.update(frame.payload)
                    written += frame.payload.size
                    index++
                }
                val replyHash = Wire.hex(digest.digest())
                assertEquals("the resumed reply file must hash", reply.getString("sha256"), replyHash)
                sendReplyReceipt(out, session, true, written, replyHash, partial.length())
                // The receiver closes the connection once it has the receipt.
                assertEquals("the receiver did not finish after the reply receipt", -1, input.read())
            }
        } finally {
            process.destroy()
            if (!process.waitFor(10, TimeUnit.SECONDS)) process.destroyForcibly()
        }
    }

    /**
     * The harness in its default mode has to behave like the phone app: one file in,
     * a receipt, and nothing else. This is the check that the test tool matches v7.
     */
    @Test(timeout = 60_000)
    fun thePlainHarnessAcceptsAFileAndSendsNothingBack() {
        val binary = System.getenv("BARID_RECEIVER")
        if (binary.isNullOrBlank()) {
            if (System.getenv("BARID_REQUIRE_INTEROP") == "1") {
                throw IllegalStateException(
                    "BARID_REQUIRE_INTEROP is set but BARID_RECEIVER is not, so this test would have been skipped",
                )
            }
            assumeTrue("BARID_RECEIVER is not set: no harness to test against", false)
            return
        }
        val exe = File(binary)
        assertTrue("harness not found at $binary", exe.isFile)

        val work = File(System.getProperty("java.io.tmpdir"), "barid-plain-" + System.nanoTime())
        work.mkdirs()
        val process = ProcessBuilder(exe.absolutePath, "--no-mdns")
            .directory(work)
            .redirectErrorStream(true)
            .start()
        try {
            val port = readPort(process)
            val size = 1024L * 1024
            val source = File(work, "barid-plain.bin")
            val sha = writeFile(source, size)
            Socket().use { socket ->
                socket.connect(InetSocketAddress("127.0.0.1", port), 10_000)
                socket.soTimeout = 30_000
                socket.tcpNoDelay = true
                val out = BufferedOutputStream(socket.getOutputStream(), Wire.CHUNK_SIZE)
                val input = BufferedInputStream(socket.getInputStream(), Wire.CHUNK_SIZE)
                val session = ByteArray(16) { 5 }
                assertEquals(0L, askResume(out, input, session, source, sha, size))
                sendManifest(out, session, source, sha, 0L)
                sendChunks(out, session, source, 0L, null)
                out.flush()

                val receipt = Wire.readFrame(input)
                assertEquals(Wire.FILE_INDEX_RECEIPT, receipt.fileIndex)
                val json = JSONObject(String(receipt.payload, Charsets.UTF_8))
                assertTrue("the harness rejected the file: $json", json.getBoolean("ok"))
                assertEquals(sha, json.getString("sha256"))
                assertEquals(
                    "the harness must send nothing after the receipt, like the app does",
                    -1,
                    input.read(),
                )
            }
        } finally {
            process.destroy()
            if (!process.waitFor(10, TimeUnit.SECONDS)) process.destroyForcibly()
        }
    }

    private fun answerResume(out: java.io.OutputStream, session: ByteArray, offset: Long) {
        Wire.writeFrame(
            out,
            session,
            Wire.FILE_INDEX_RESUME,
            Wire.INDEX_RESPONDER_FILE,
            JSONObject().put("offset", offset).toString().toByteArray(Charsets.UTF_8),
        )
        out.flush()
    }

    private fun sendReplyReceipt(
        out: java.io.OutputStream,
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
            Wire.INDEX_RESPONDER_FILE,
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
        out: java.io.OutputStream,
        input: java.io.InputStream,
        session: ByteArray,
        source: File,
        sha: String,
        size: Long,
    ): Long {
        Wire.writeFrame(
            out,
            session,
            Wire.FILE_INDEX_RESUME,
            Wire.INDEX_INITIATOR_FILE,
            JSONObject().put("sha256", sha).put("size", size).put("name", source.name).toString()
                .toByteArray(Charsets.UTF_8),
        )
        out.flush()
        val answer = Wire.readFrame(input)
        assertEquals(Wire.FILE_INDEX_RESUME, answer.fileIndex)
        return JSONObject(String(answer.payload, Charsets.UTF_8)).getLong("offset")
    }

    private fun sendManifest(out: java.io.OutputStream, session: ByteArray, source: File, sha: String, offset: Long) {
        val manifest = JSONObject()
            .put("name", source.name)
            .put("size", source.length())
            .put("sha256", sha)
            .put("offset", offset)
            .toString()
            .toByteArray(Charsets.UTF_8)
        Wire.writeFrame(out, session, Wire.FILE_INDEX_MANIFEST, Wire.INDEX_INITIATOR_FILE, manifest)
    }

    /** Sends the chunks from `offset` on, or only the first `limit` of them. */
    private fun sendChunks(
        out: java.io.OutputStream,
        session: ByteArray,
        source: File,
        offset: Long,
        limit: Int?,
    ) {
        val buffer = ByteArray(Wire.CHUNK_SIZE)
        var index = (offset / Wire.CHUNK_SIZE).toInt()
        var sent = 0
        FileInputStream(source).use { fileIn ->
            var toSkip = offset
            while (toSkip > 0) {
                val skipped = fileIn.skip(toSkip)
                if (skipped <= 0) throw IllegalStateException("could not skip to the resume point")
                toSkip -= skipped
            }
            while (limit == null || sent < limit) {
                var filled = 0
                while (filled < buffer.size) {
                    val read = fileIn.read(buffer, filled, buffer.size - filled)
                    if (read < 0) break
                    filled += read
                }
                if (filled <= 0) break
                val chunk = if (filled == buffer.size) buffer else buffer.copyOf(filled)
                Wire.writeFrame(out, session, Wire.INDEX_INITIATOR_FILE, index, chunk)
                index++
                sent++
            }
        }
    }

    /** Waits until the receiver has recorded the bytes it kept from the dropped attempt. */
    private fun awaitPartial(work: File, sha: String, size: Long, expected: Long) {
        val dir = File(File(work, "barid-received"), ".barid-partial")
        val part = File(dir, "$sha-$size.part")
        val meta = File(dir, "$sha-$size.json")
        val deadline = System.currentTimeMillis() + 20_000
        while (System.currentTimeMillis() < deadline) {
            val recorded = try {
                JSONObject(meta.readText()).getLong("bytes")
            } catch (t: Throwable) {
                0L
            }
            if (part.length() == expected && recorded == expected) return
            Thread.sleep(100)
        }
        throw IllegalStateException(
            "the receiver did not keep the dropped attempt: part=${part.length()} meta=${meta.exists()}",
        )
    }

    private fun sha256Of(file: File): String {
        val digest = MessageDigest.getInstance("SHA-256")
        FileInputStream(file).use { input ->
            val buffer = ByteArray(Wire.CHUNK_SIZE)
            while (true) {
                val n = input.read(buffer)
                if (n < 0) break
                digest.update(buffer, 0, n)
            }
        }
        return Wire.hex(digest.digest())
    }

    private fun readPort(process: Process): Int {
        val pattern = Pattern.compile("transfer\\s+port\\s+(\\d+)")
        val deadline = System.currentTimeMillis() + 30_000
        val reader = process.inputStream.bufferedReader()
        while (System.currentTimeMillis() < deadline) {
            val line = reader.readLine() ?: break
            val match = pattern.matcher(line)
            if (match.find()) return match.group(1).toInt()
        }
        throw IllegalStateException("the receiver never printed its port")
    }

    private fun writeFile(target: File, size: Long): String {
        val digest = MessageDigest.getInstance("SHA-256")
        var state = 0x2545F4914F6CDD1DL
        val buffer = ByteArray(Wire.CHUNK_SIZE)
        var written = 0L
        FileOutputStream(target).use { out ->
            while (written < size) {
                val n = minOf(buffer.size.toLong(), size - written).toInt()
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
        return Wire.hex(digest.digest())
    }
}
