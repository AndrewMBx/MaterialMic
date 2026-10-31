package io.github.andrewmbx.materialmic.net

import org.json.JSONObject
import java.io.EOFException
import java.io.InputStream
import java.io.OutputStream

/** Control channel framing: `u16 length` + body (JSON, encrypted after `welcome`). */
object Wire {
    const val MAX_FRAME = 16_384

    private fun writeFrame(out: OutputStream, body: ByteArray) {
        require(body.size <= MAX_FRAME) { "frame too large" }
        out.write(byteArrayOf((body.size ushr 8).toByte(), body.size.toByte()))
        out.write(body)
        out.flush()
    }

    private fun readFully(input: InputStream, size: Int): ByteArray {
        val buffer = ByteArray(size)
        var done = 0
        while (done < size) {
            val n = input.read(buffer, done, size - done)
            if (n < 0) throw EOFException("connection closed")
            done += n
        }
        return buffer
    }

    private fun readFrame(input: InputStream): ByteArray {
        val length = readFully(input, 2).let { ((it[0].toInt() and 0xFF) shl 8) or (it[1].toInt() and 0xFF) }
        require(length <= MAX_FRAME) { "frame too large" }
        return readFully(input, length)
    }

    fun write(out: OutputStream, json: JSONObject, sealer: Crypto.Sealer? = null) {
        val plain = json.toString().toByteArray(Charsets.UTF_8)
        writeFrame(out, sealer?.seal(plain) ?: plain)
    }

    fun read(input: InputStream, opener: Crypto.Sealer? = null): JSONObject {
        val body = readFrame(input)
        val plain = opener?.open(body) ?: body
        return JSONObject(String(plain, Charsets.UTF_8))
    }

    // ---- Audio packet header ----

    const val AUDIO_HEADER_LEN = 14

    fun audioHeader(sid: Int, counter: Long): ByteArray {
        val h = ByteArray(AUDIO_HEADER_LEN)
        h[0] = 1 // version
        h[1] = 0 // kind: audio
        for (i in 0 until 4) h[2 + i] = (sid ushr (24 - 8 * i)).toByte()
        for (i in 0 until 8) h[6 + i] = (counter ushr (56 - 8 * i)).toByte()
        return h
    }
}
