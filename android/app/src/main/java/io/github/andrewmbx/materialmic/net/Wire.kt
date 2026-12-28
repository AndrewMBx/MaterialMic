package io.github.andrewmbx.materialmic.net

import org.json.JSONObject
import java.io.EOFException
import java.io.InputStream
import java.io.OutputStream

/** Control channel framing: `u16 length` + body (JSON, encrypted after `welcome`). */
object Wire {
    const val MAX_FRAME = 16_384

    /** Top bit of the length: the frame is audio (Bluetooth only, see docs/PROTOCOL.md). */
    private const val AUDIO_BIT = 0x8000

    private fun framed(body: ByteArray, flag: Int): ByteArray {
        val frame = ByteArray(2 + body.size)
        val length = body.size or flag
        frame[0] = (length ushr 8).toByte()
        frame[1] = length.toByte()
        body.copyInto(frame, 2)
        return frame
    }

    /** An audio datagram (header and sealed audio) as a frame of the stream. */
    fun audioFrame(datagram: ByteArray): ByteArray {
        require(datagram.size < AUDIO_BIT) { "frame too large" }
        return framed(datagram, AUDIO_BIT)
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

    /** A control message as the bytes to send (sealing counts: send them in the order made). */
    fun frame(json: JSONObject, sealer: Crypto.Sealer? = null): ByteArray {
        val plain = json.toString().toByteArray(Charsets.UTF_8)
        val body = sealer?.seal(plain) ?: plain
        require(body.size <= MAX_FRAME) { "frame too large" }
        return framed(body, 0)
    }

    fun write(out: OutputStream, json: JSONObject, sealer: Crypto.Sealer? = null) {
        out.write(frame(json, sealer))
        out.flush()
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
