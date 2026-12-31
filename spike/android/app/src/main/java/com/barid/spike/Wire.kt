package com.barid.spike

import java.io.EOFException
import java.io.InputStream
import java.io.OutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.security.MessageDigest

/**
 * The Barid spike wire format. No Android dependency, so the same code runs on a
 * phone and in a JVM test. The format is documented in ../PROTOCOL-SPIKE.md.
 */
object Wire {
    const val HEADER_LEN = 60
    const val CHUNK_SIZE = 512 * 1024

    /** 0xFFFFFFFF: the manifest frame of the file named by chunkIndex. */
    const val FILE_INDEX_MANIFEST = -1
    /** 0xFFFFFFFE: the receiver's receipt for what it wrote. */
    const val FILE_INDEX_RECEIPT = -2
    /** 0xFFFFFFFD: resume negotiation, both directions. */
    const val FILE_INDEX_RESUME = -3
    /** The initiator's own file. */
    const val INDEX_INITIATOR_FILE = 0
    /** The responder's file. */
    const val INDEX_RESPONDER_FILE = 1

    class Frame(
        val session: ByteArray,
        val fileIndex: Int,
        val chunkIndex: Int,
        val payload: ByteArray,
    )

    private val digest = ThreadLocal.withInitial { MessageDigest.getInstance("SHA-256") }

    fun sha256(bytes: ByteArray): ByteArray = digest.get()!!.digest(bytes)

    fun hex(bytes: ByteArray): String {
        val out = StringBuilder(bytes.size * 2)
        for (byte in bytes) out.append(HEX[(byte.toInt() shr 4) and 0xf]).append(HEX[byte.toInt() and 0xf])
        return out.toString()
    }

    private val HEX = "0123456789abcdef".toCharArray()

    /** The 60-byte header on its own. */
    fun header(session: ByteArray, fileIndex: Int, chunkIndex: Int, payload: ByteArray): ByteArray {
        require(session.size == 16) { "session id must be 16 bytes" }
        require(payload.size <= CHUNK_SIZE) { "payload of ${payload.size} bytes exceeds the chunk size" }
        val header = ByteBuffer.allocate(HEADER_LEN).order(ByteOrder.BIG_ENDIAN)
        header.put(session)
        header.putInt(fileIndex)
        header.putInt(chunkIndex)
        header.putInt(payload.size)
        header.put(sha256(payload))
        return header.array()
    }

    fun encodeFrame(session: ByteArray, fileIndex: Int, chunkIndex: Int, payload: ByteArray): ByteArray {
        val header = header(session, fileIndex, chunkIndex, payload)
        val frame = ByteArray(HEADER_LEN + payload.size)
        System.arraycopy(header, 0, frame, 0, HEADER_LEN)
        System.arraycopy(payload, 0, frame, HEADER_LEN, payload.size)
        return frame
    }

    /** Writes header and payload without copying the payload into a second buffer. */
    fun writeFrame(out: OutputStream, session: ByteArray, fileIndex: Int, chunkIndex: Int, payload: ByteArray) {
        out.write(header(session, fileIndex, chunkIndex, payload))
        out.write(payload)
    }

    fun decodeFrame(bytes: ByteArray): Frame {
        require(bytes.size >= HEADER_LEN) { "frame shorter than the header" }
        val buffer = ByteBuffer.wrap(bytes).order(ByteOrder.BIG_ENDIAN)
        buffer.position(16)
        val fileIndex = buffer.int
        val chunkIndex = buffer.int
        val length = buffer.int
        require(length >= 0 && length <= CHUNK_SIZE) { "frame length $length is out of range" }
        require(bytes.size == HEADER_LEN + length) { "frame says $length payload bytes but carries ${bytes.size - HEADER_LEN}" }
        val payload = ByteArray(length)
        System.arraycopy(bytes, HEADER_LEN, payload, 0, length)
        val digest = ByteArray(32)
        System.arraycopy(bytes, 28, digest, 0, 32)
        require(sha256(payload).contentEquals(digest)) { "chunk $chunkIndex of file $fileIndex: hash mismatch" }
        val session = ByteArray(16)
        System.arraycopy(bytes, 0, session, 0, 16)
        return Frame(session, fileIndex, chunkIndex, payload)
    }

    fun readFrame(input: InputStream): Frame {
        val header = ByteArray(HEADER_LEN)
        readFully(input, header)
        val length = ByteBuffer.wrap(header).order(ByteOrder.BIG_ENDIAN).also { it.position(24) }.int
        require(length >= 0 && length <= CHUNK_SIZE) { "frame length $length is out of range" }
        val payload = ByteArray(length)
        readFully(input, payload)
        val whole = ByteArray(HEADER_LEN + length)
        System.arraycopy(header, 0, whole, 0, HEADER_LEN)
        System.arraycopy(payload, 0, whole, HEADER_LEN, length)
        return decodeFrame(whole)
    }

    fun readFully(input: InputStream, target: ByteArray) {
        var offset = 0
        while (offset < target.size) {
            val read = input.read(target, offset, target.size - offset)
            if (read < 0) throw EOFException("connection closed after $offset of ${target.size} bytes")
            offset += read
        }
    }
}
