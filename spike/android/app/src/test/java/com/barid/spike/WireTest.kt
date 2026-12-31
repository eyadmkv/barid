package com.barid.spike

import org.json.JSONObject
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/**
 * Runs the phone's wire code on the JVM against the same golden vectors the Rust
 * tests read. A disagreement between the two encoders fails here, in CI, instead
 * of on someone's network.
 */
class WireTest {

    private fun vectors(): JSONObject {
        val stream = javaClass.getResourceAsStream("/golden-vectors.json")
            ?: throw IllegalStateException("golden-vectors.json is not on the test classpath")
        return JSONObject(stream.bufferedReader().readText())
    }

    private fun unhex(text: String): ByteArray {
        require(text.length % 2 == 0) { "odd-length hex" }
        return ByteArray(text.length / 2) { index ->
            text.substring(index * 2, index * 2 + 2).toInt(16).toByte()
        }
    }

    @Test
    fun theGoldenVectorsAreTheFormatThisCodeWrites() {
        val doc = vectors()
        assertEquals(Wire.HEADER_LEN, doc.getInt("header_len"))
        assertEquals(Wire.CHUNK_SIZE, doc.getInt("chunk_size"))
        assertEquals(Wire.FILE_INDEX_MANIFEST.toLong() and 0xffffffffL, doc.getLong("manifest_file_index"))
        assertEquals(Wire.FILE_INDEX_RECEIPT.toLong() and 0xffffffffL, doc.getLong("receipt_file_index"))

        val list = doc.getJSONArray("vectors")
        for (index in 0 until list.length()) {
            val vector = list.getJSONObject(index)
            val name = vector.getString("name")
            val session = unhex(vector.getString("session"))
            val fileIndex = vector.getLong("file_index").toInt()
            val chunkIndex = vector.getLong("chunk_index").toInt()
            val payload = unhex(vector.getString("payload"))
            val expected = unhex(vector.getString("frame"))

            assertArrayEquals(
                "the encoder disagrees with vector \"$name\"",
                expected,
                Wire.encodeFrame(session, fileIndex, chunkIndex, payload),
            )

            val decoded = Wire.decodeFrame(expected)
            assertArrayEquals("session, vector \"$name\"", session, decoded.session)
            assertEquals("file index, vector \"$name\"", fileIndex, decoded.fileIndex)
            assertEquals("chunk index, vector \"$name\"", chunkIndex, decoded.chunkIndex)
            assertArrayEquals("payload, vector \"$name\"", payload, decoded.payload)
        }
    }

    @Test
    fun aFlippedBitInAVectorIsRejected() {
        val doc = vectors()
        val wanted = doc.getJSONObject("corrupt").getString("from_vector")
        val list = doc.getJSONArray("vectors")
        var frame: ByteArray? = null
        for (index in 0 until list.length()) {
            val vector = list.getJSONObject(index)
            if (vector.getString("name") == wanted) frame = unhex(vector.getString("frame"))
        }
        val corrupted = frame ?: throw IllegalStateException("the corrupt case names a vector that does not exist")
        corrupted[corrupted.size - 1] = (corrupted[corrupted.size - 1].toInt() xor 0x01).toByte()
        try {
            Wire.decodeFrame(corrupted)
            fail("a corrupted frame decoded without complaint")
        } catch (expected: IllegalArgumentException) {
            assertTrue(expected.message!!.contains("hash mismatch"))
        }
    }

    @Test
    fun aPayloadLargerThanTheChunkSizeIsRejected() {
        try {
            Wire.encodeFrame(ByteArray(16), 0, 0, ByteArray(Wire.CHUNK_SIZE + 1))
            fail("a payload over the chunk size was accepted")
        } catch (expected: IllegalArgumentException) {
            assertTrue(expected.message!!.contains("chunk size"))
        }
    }

    @Test
    fun theChunkSizeIsTheDocumentedOne() {
        assertEquals(60, Wire.HEADER_LEN)
        assertEquals(524288, Wire.CHUNK_SIZE)
    }
}
