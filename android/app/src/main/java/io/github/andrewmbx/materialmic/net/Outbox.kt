package io.github.andrewmbx.materialmic.net

import java.io.OutputStream
import java.util.concurrent.TimeUnit
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

/**
 * One writer thread for a stream that carries both control and audio (Bluetooth): a write that
 * stalls never holds up the capture or the control loop. Control frames go first, in order; when the
 * link falls behind, the oldest audio is dropped (the PC conceals it). Frames come ready made.
 */
internal class Outbox(private val output: OutputStream, private val onError: (Exception) -> Unit) {
    private val lock = ReentrantLock()
    private val changed = lock.newCondition()
    private val control = ArrayDeque<ByteArray>()
    private val audio = ArrayDeque<ByteArray>()
    private var writing = false
    private var closed = false

    private val thread = Thread({ run() }, "MaterialMic-link-writer").also {
        it.isDaemon = true
        it.start()
    }

    fun control(frame: ByteArray) = lock.withLock {
        control.addLast(frame)
        changed.signalAll()
    }

    fun audio(frame: ByteArray) = lock.withLock {
        while (audio.size >= MAX_AUDIO) audio.removeFirst()
        audio.addLast(frame)
        changed.signalAll()
    }

    /** Waits for the control frames to be written; false if they were not in time. */
    fun drain(millis: Long): Boolean = lock.withLock {
        var left = TimeUnit.MILLISECONDS.toNanos(millis)
        while (!closed && (writing || control.isNotEmpty())) {
            if (left <= 0) return@withLock false
            left = changed.awaitNanos(left)
        }
        !closed
    }

    fun close() = lock.withLock {
        closed = true
        control.clear()
        audio.clear()
        changed.signalAll()
    }

    private fun run() {
        try {
            while (true) {
                val frame = lock.withLock {
                    writing = false
                    changed.signalAll()
                    while (!closed && control.isEmpty() && audio.isEmpty()) changed.await()
                    if (closed) return
                    writing = true
                    if (control.isNotEmpty()) control.removeFirst() else audio.removeFirst()
                }
                output.write(frame)
                output.flush()
            }
        } catch (e: Exception) {
            close()
            onError(e)
        }
    }

    private companion object {
        /** 200 ms of 20 ms frames. */
        const val MAX_AUDIO = 10
    }
}
