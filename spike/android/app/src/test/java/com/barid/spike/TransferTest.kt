package com.barid.spike

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.File
import java.io.FileOutputStream
import java.net.ServerSocket
import java.net.Socket
import java.security.MessageDigest

/**
 * The app as both ends, in one JVM process: the real sender talking to the real
 * receiver over a loopback socket. This is the closest CI can get to two phones
 * without two phones.
 */
class TransferTest {

    private fun work(tag: String): File {
        val dir = File(System.getProperty("java.io.tmpdir"), "barid-transfer-$tag-" + System.nanoTime())
        dir.mkdirs()
        return dir
    }

    private fun source(dir: File, size: Int, seed: Long = 0x2545F4914F6CDD1DL): Pair<File, String> {
        val file = File(dir, "source.bin")
        val digest = MessageDigest.getInstance("SHA-256")
        var state = seed
        val buffer = ByteArray(Wire.CHUNK_SIZE)
        var written = 0L
        FileOutputStream(file).use { out ->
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
        return file to Wire.hex(digest.digest())
    }

    private class Receiver(val server: ServerSocket, val thread: Thread, val results: MutableList<Transfer.ReceiveResult>)

    private fun startReceiver(dir: File, connections: Int): Receiver {
        val server = ServerSocket(0)
        val results = mutableListOf<Transfer.ReceiveResult>()
        val thread = Thread {
            repeat(connections) {
                val socket = server.accept()
                results.add(
                    Transfer.receive(
                        socket = socket,
                        partials = Transfer.PartialStore(File(dir, "partials")),
                        outDir = File(dir, "received"),
                    ),
                )
                socket.close()
            }
        }
        thread.isDaemon = true
        thread.start()
        return Receiver(server, thread, results)
    }

    private fun connect(server: ServerSocket): () -> Socket = {
        Socket().apply { connect(java.net.InetSocketAddress("127.0.0.1", server.localPort), 10_000) }
    }

    @Test(timeout = 60_000)
    fun aFileGoesFromOnePhoneToTheOther() {
        val dir = work("plain")
        val (file, sha) = source(dir, 2 * 1024 * 1024)
        val receiver = startReceiver(dir, 1)

        val result = Transfer.send(connect(receiver.server), file, "source.bin", sha)

        receiver.thread.join(20_000)
        assertTrue("the sender reported failure", result.ok)
        assertEquals(1, result.attempts)
        assertEquals(0L, result.resumedFrom)
        assertTrue("the receiver reported failure", receiver.results.single().ok)
        val landed = File(File(dir, "received"), "source.bin")
        assertTrue("the file is not on disk", landed.isFile)
        assertEquals(sha, Transfer.sha256(landed))
    }

    @Test(timeout = 60_000)
    fun aDroppedTransferResumesWhereItStopped() {
        val dir = work("resume")
        val (file, sha) = source(dir, 3 * Wire.CHUNK_SIZE + 4096)
        val partials = Transfer.PartialStore(File(dir, "partials"))

        // First connection: two chunks arrive, then the link dies.
        val first = ServerSocket(0)
        val firstThread = Thread {
            val socket = first.accept()
            socket.use {
                val input = BufferedInputStream(it.getInputStream(), Wire.CHUNK_SIZE)
                val out = BufferedOutputStream(it.getOutputStream(), Wire.CHUNK_SIZE)
                val query = Wire.readFrame(input)
                assertEquals(Wire.FILE_INDEX_RESUME, query.fileIndex)
                val asked = JSONObject(String(query.payload, Charsets.UTF_8))
                val identity = partials.identity(asked.getString("sha256"), asked.getString("name"), asked.getLong("size"))
                Wire.writeFrame(
                    out, query.session, Wire.FILE_INDEX_RESUME, 0,
                    JSONObject().put("offset", partials.offset(identity)).toString().toByteArray(Charsets.UTF_8),
                )
                out.flush()
                val manifest = Wire.readFrame(input)
                assertEquals(Wire.FILE_INDEX_MANIFEST, manifest.fileIndex)
                val size = JSONObject(String(manifest.payload, Charsets.UTF_8)).getLong("size")
                val part = partials.prepare(identity)
                java.io.RandomAccessFile(part, "rw").use { raf ->
                    raf.setLength(0)
                    var written = 0L
                    while (written < 2L * Wire.CHUNK_SIZE && written < size) {
                        val chunk = Wire.readFrame(input)
                        raf.write(chunk.payload)
                        written += chunk.payload.size
                    }
                    partials.record(identity, written)
                }
                // No receipt: the connection just ends.
            }
        }
        firstThread.isDaemon = true
        firstThread.start()
        try {
            Transfer.send(connect(first), file, "source.bin", sha)
        } catch (t: Throwable) {
            // The first attempt is expected to fail: there is no receipt.
        }
        firstThread.join(20_000)
        val identity = partials.identity(sha, "source.bin", file.length())
        assertEquals(2L * Wire.CHUNK_SIZE, partials.offset(identity))

        // Second connection: the real receiver picks up from the partial.
        val receiver = startReceiver(dir, 1)
        val result = Transfer.send(connect(receiver.server), file, "source.bin", sha)
        receiver.thread.join(20_000)

        assertTrue("the resumed send failed", result.ok)
        assertEquals("the sender did not resume", 2L * Wire.CHUNK_SIZE, result.resumedFrom)
        val landed = File(File(dir, "received"), "source.bin")
        assertEquals("the whole-file hash must match", sha, Transfer.sha256(landed))
        assertFalse("the partial must be gone", partials.part(identity).exists())
    }

    @Test(timeout = 60_000)
    fun aRejectedFileIsSentAgainInTheSameRun() {
        val dir = work("retry")
        val (file, sha) = source(dir, 1024 * 1024)
        val server = ServerSocket(0)

        // First connection accepts the bytes and then says the hash did not match.
        // Second connection is the real receiver, which should get the whole file again.
        val results = mutableListOf<Transfer.ReceiveResult>()
        val thread = Thread {
            server.accept().use { socket ->
                val input = BufferedInputStream(socket.getInputStream(), Wire.CHUNK_SIZE)
                val out = BufferedOutputStream(socket.getOutputStream(), Wire.CHUNK_SIZE)
                val query = Wire.readFrame(input)
                Wire.writeFrame(
                    out, query.session, Wire.FILE_INDEX_RESUME, 0,
                    JSONObject().put("offset", 0L).toString().toByteArray(Charsets.UTF_8),
                )
                out.flush()
                val manifest = Wire.readFrame(input)
                val size = JSONObject(String(manifest.payload, Charsets.UTF_8)).getLong("size")
                var read = 0L
                while (read < size) {
                    read += Wire.readFrame(input).payload.size
                }
                Wire.writeFrame(
                    out, query.session, Wire.FILE_INDEX_RECEIPT, 0,
                    JSONObject()
                        .put("ok", false)
                        .put("size", size)
                        .put("sha256", "0000")
                        .put("restart", true)
                        .toString()
                        .toByteArray(Charsets.UTF_8),
                )
                out.flush()
            }
            server.accept().use { socket ->
                results.add(
                    Transfer.receive(
                        socket = socket,
                        partials = Transfer.PartialStore(File(dir, "partials")),
                        outDir = File(dir, "received"),
                    ),
                )
            }
        }
        thread.isDaemon = true
        thread.start()

        val result = Transfer.send(connect(server), file, "source.bin", sha)
        thread.join(20_000)

        assertTrue("the retry should have succeeded", result.ok)
        assertEquals("the sender must retry exactly once", 2, result.attempts)
        assertTrue("the second attempt should have landed", results.single().ok)
        assertEquals(sha, Transfer.sha256(File(File(dir, "received"), "source.bin")))
    }

    @Test(timeout = 60_000)
    fun aResumedFileWithTheWrongPrefixIsDiscardedAndSentAgain() {
        val dir = work("badprefix")
        val (file, sha) = source(dir, 2 * Wire.CHUNK_SIZE + 1234)
        val partials = Transfer.PartialStore(File(dir, "partials"))
        val identity = partials.identity(sha, "source.bin", file.length())
        // A prefix that is not the real content, as if an earlier attempt wrote the
        // wrong bytes or a different file used the same identity.
        partials.prepare(identity).writeBytes(ByteArray(Wire.CHUNK_SIZE))
        partials.record(identity, Wire.CHUNK_SIZE.toLong())

        // Two connections: the first is rejected after the bad prefix, the retry
        // arrives on a fresh one.
        val receiver = startReceiver(dir, 2)
        val result = Transfer.send(connect(receiver.server), file, "source.bin", sha)
        receiver.thread.join(20_000)

        assertTrue("the sender should have recovered", result.ok)
        assertEquals("the sender must retry once after the bad prefix", 2, result.attempts)
        assertEquals("the file must be the real one", sha, Transfer.sha256(File(File(dir, "received"), "source.bin")))
    }
}
