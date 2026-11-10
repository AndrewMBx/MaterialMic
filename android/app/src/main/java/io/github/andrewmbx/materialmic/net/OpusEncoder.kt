package io.github.andrewmbx.materialmic.net

import android.media.MediaCodec
import android.media.MediaFormat
import java.nio.ByteBuffer
import java.nio.ByteOrder

/** Opus encoding with the phone's own hardware/software codec (Android 10+), no extra library. */
class OpusEncoder private constructor(private val codec: MediaCodec, private val channels: Int) : AutoCloseable {
    private val info = MediaCodec.BufferInfo()
    private var timestampUs = 0L

    /** Encodes one 20 ms frame (960 samples per channel, interleaved). Returns the packets that are ready (usually one). */
    fun encode(pcm: ShortArray, count: Int): List<ByteArray> {
        val packets = ArrayList<ByteArray>(2)
        val inIndex = codec.dequeueInputBuffer(INPUT_TIMEOUT_US)
        if (inIndex >= 0) {
            val buffer = codec.getInputBuffer(inIndex) ?: return packets
            buffer.clear()
            buffer.order(ByteOrder.LITTLE_ENDIAN).asShortBuffer().put(pcm, 0, count)
            codec.queueInputBuffer(inIndex, 0, count * 2, timestampUs, 0)
            timestampUs += count / channels * 1_000_000L / SAMPLE_RATE
        }
        var wait = OUTPUT_TIMEOUT_US
        while (true) {
            val outIndex = codec.dequeueOutputBuffer(info, wait)
            wait = 0
            if (outIndex < 0) break
            val buffer: ByteBuffer? = codec.getOutputBuffer(outIndex)
            if (buffer != null && info.size > 0 && info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG == 0) {
                val bytes = ByteArray(info.size)
                buffer.position(info.offset)
                buffer.get(bytes)
                packets += bytes
            }
            codec.releaseOutputBuffer(outIndex, false)
        }
        return packets
    }

    override fun close() {
        try {
            codec.stop()
        } catch (e: IllegalStateException) {
            // Not started.
        }
        codec.release()
    }

    companion object {
        const val SAMPLE_RATE = 48_000
        private const val BIT_RATE = 32_000
        private const val INPUT_TIMEOUT_US = 5_000L
        private const val OUTPUT_TIMEOUT_US = 5_000L

        /** Returns null if this phone cannot encode Opus; the caller then sends raw audio. */
        fun create(channels: Int = 1, bitrateKbps: Int = 0): OpusEncoder? = try {
            val format = MediaFormat.createAudioFormat(MediaFormat.MIMETYPE_AUDIO_OPUS, SAMPLE_RATE, channels)
            format.setInteger(MediaFormat.KEY_BIT_RATE, if (bitrateKbps > 0) bitrateKbps * 1000 else BIT_RATE * channels)
            val codec = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_AUDIO_OPUS)
            try {
                codec.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
                codec.start()
                OpusEncoder(codec, channels)
            } catch (e: Exception) {
                codec.release()
                null
            }
        } catch (e: Exception) {
            null
        }
    }
}
