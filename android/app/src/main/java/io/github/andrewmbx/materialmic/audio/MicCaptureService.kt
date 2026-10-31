package io.github.andrewmbx.materialmic.audio

import android.annotation.SuppressLint
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioRecord
import android.media.MicrophoneDirection
import android.media.audiofx.AcousticEchoCanceler
import android.media.audiofx.AutomaticGainControl
import android.media.audiofx.NoiseSuppressor
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import io.github.andrewmbx.materialmic.MainActivity
import io.github.andrewmbx.materialmic.R
import io.github.andrewmbx.materialmic.settings.SettingsStore
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.math.abs
import kotlin.math.sqrt

/**
 * Foreground service that keeps capturing from the microphone while the app is in the
 * background. For now it only measures the level; sending audio to the PC comes later.
 *
 * Starting it again while it runs restarts the capture with the latest saved settings.
 */
class MicCaptureService : Service() {

    private val mainHandler = Handler(Looper.getMainLooper())
    private var worker: Thread? = null
    private var stopFlag: AtomicBoolean? = null

    @Volatile
    private var generation = 0

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            stopCapture()
            stopSelf()
            return START_NOT_STICKY
        }
        try {
            startInForeground()
        } catch (e: Exception) {
            CaptureStatus.update { it.copy(running = false, errorRes = R.string.error_capture) }
            stopSelf()
            return START_NOT_STICKY
        }
        startCapture()
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        stopCapture()
        super.onDestroy()
    }

    private fun startInForeground() {
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(
                CHANNEL_ID,
                getString(R.string.notification_channel_name),
                NotificationManager.IMPORTANCE_LOW,
            ),
        )
        val openApp = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val stop = PendingIntent.getService(
            this,
            1,
            Intent(this, MicCaptureService::class.java).setAction(ACTION_STOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val notification = NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_mic)
            .setContentTitle(getString(R.string.notification_title))
            .setContentIntent(openApp)
            .addAction(0, getString(R.string.action_stop), stop)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setCategory(NotificationCompat.CATEGORY_SERVICE)
            .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
            .build()
        startForeground(NOTIFICATION_ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)
    }

    private fun startCapture() {
        stopCapture()
        val store = SettingsStore(this)
        val settings = store.load()
        LiveControls.setVolume(store.loadVolume())
        val stop = AtomicBoolean(false)
        val id = ++generation
        stopFlag = stop
        worker = Thread({ runCapture(settings, stop, id) }, "MaterialMic-capture").also { it.start() }
    }

    private fun stopCapture() {
        stopFlag?.set(true)
        worker?.join(STOP_JOIN_MS)
        worker = null
        stopFlag = null
    }

    @SuppressLint("MissingPermission")
    private fun runCapture(settings: MicSettings, stop: AtomicBoolean, id: Int) {
        var record: AudioRecord? = null
        var echo: AcousticEchoCanceler? = null
        var noise: NoiseSuppressor? = null
        var gain: AutomaticGainControl? = null
        try {
            val format = AudioFormat.Builder()
                .setEncoding(ENCODING)
                .setSampleRate(SAMPLE_RATE)
                .setChannelMask(CHANNEL_MASK)
                .build()
            val minBuffer = AudioRecord.getMinBufferSize(SAMPLE_RATE, CHANNEL_MASK, ENCODING)
            check(minBuffer > 0) { "Unsupported audio parameters" }

            val created = AudioRecord.Builder()
                .setAudioSource(settings.source.androidSource)
                .setAudioFormat(format)
                .setBufferSizeInBytes(maxOf(minBuffer, FRAME_SAMPLES * 2 * BUFFER_FRAMES))
                .build()
            record = created
            check(created.state == AudioRecord.STATE_INITIALIZED) { "AudioRecord not initialized" }

            applyRouting(created, settings)

            val session = created.audioSessionId
            if (settings.echoCancellation && AcousticEchoCanceler.isAvailable()) {
                echo = AcousticEchoCanceler.create(session)?.also { it.enabled = true }
            }
            if (settings.noiseSuppression && NoiseSuppressor.isAvailable()) {
                noise = NoiseSuppressor.create(session)?.also { it.enabled = true }
            }
            if (settings.autoGain && AutomaticGainControl.isAvailable()) {
                gain = AutomaticGainControl.create(session)?.also { it.enabled = true }
            }

            created.startRecording()
            val activeEcho = echo?.enabled == true
            val activeNoise = noise?.enabled == true
            val activeGain = gain?.enabled == true
            if (id == generation) {
                CaptureStatus.update {
                    CaptureState(
                        running = true,
                        echoActive = activeEcho,
                        noiseActive = activeNoise,
                        gainActive = activeGain,
                    )
                }
            }

            val buffer = ShortArray(FRAME_SAMPLES)
            var frames = 0
            while (!stop.get()) {
                val read = created.read(buffer, 0, buffer.size)
                check(read >= 0) { "AudioRecord.read failed: $read" }
                frames++
                applyLiveControls(buffer, read)
                if (read > 0 && frames % LEVEL_EVERY_FRAMES == 0 && id == generation) {
                    publishLevel(buffer, read)
                }
            }
        } catch (e: Exception) {
            if (id == generation) {
                CaptureStatus.update { it.copy(errorRes = R.string.error_capture) }
            }
        } finally {
            echo?.release()
            noise?.release()
            gain?.release()
            record?.let {
                try {
                    it.stop()
                } catch (e: IllegalStateException) {
                    // Already stopped or never started.
                }
                it.release()
            }
            if (id == generation) {
                CaptureStatus.update {
                    it.copy(
                        running = false,
                        level = 0f,
                        echoActive = false,
                        noiseActive = false,
                        gainActive = false,
                    )
                }
                // The loop ended by itself (an error), so shut the service down.
                if (!stop.get()) {
                    mainHandler.post { stopSelf() }
                }
            }
        }
    }

    private fun applyRouting(record: AudioRecord, settings: MicSettings) {
        val manager = getSystemService(AudioManager::class.java)
        val chosen = AudioInputs.resolve(AudioInputs.list(this), settings)
        if (chosen != null) {
            manager.getDevices(AudioManager.GET_DEVICES_INPUTS)
                .firstOrNull { it.id == chosen.id }
                ?.let { record.setPreferredDevice(it) }
        }
        when (settings.direction) {
            DirectionOption.FRONT ->
                record.setPreferredMicrophoneDirection(MicrophoneDirection.MIC_DIRECTION_TOWARDS_USER)
            DirectionOption.BACK ->
                record.setPreferredMicrophoneDirection(MicrophoneDirection.MIC_DIRECTION_AWAY_FROM_USER)
            DirectionOption.AUTO -> Unit
        }
    }

    /** Applies mute and volume to the samples, so what is sent later is what the person set. */
    private fun applyLiveControls(buffer: ShortArray, count: Int) {
        val live = LiveControls.state.value
        if (live.muted) {
            buffer.fill(0, 0, count)
        } else if (live.volume != 1f) {
            val factor = live.volume
            for (i in 0 until count) {
                buffer[i] = (buffer[i] * factor).toInt()
                    .coerceIn(Short.MIN_VALUE.toInt(), Short.MAX_VALUE.toInt())
                    .toShort()
            }
        }
    }

    private fun publishLevel(buffer: ShortArray, count: Int) {
        var peak = 0
        for (i in 0 until count) {
            val value = abs(buffer[i].toInt())
            if (value > peak) peak = value
        }
        // The square root makes the meter react more like the ear does.
        val level = sqrt(peak / 32768f).coerceIn(0f, 1f)
        CaptureStatus.update { it.copy(level = level) }
    }

    companion object {
        private const val ACTION_START = "io.github.andrewmbx.materialmic.action.START"
        private const val ACTION_STOP = "io.github.andrewmbx.materialmic.action.STOP"
        private const val CHANNEL_ID = "capture"
        private const val NOTIFICATION_ID = 1

        private const val SAMPLE_RATE = 48_000
        private const val CHANNEL_MASK = AudioFormat.CHANNEL_IN_MONO
        private const val ENCODING = AudioFormat.ENCODING_PCM_16BIT

        /** 20 ms of mono audio at 48 kHz. */
        private const val FRAME_SAMPLES = SAMPLE_RATE / 50
        private const val BUFFER_FRAMES = 4

        /** Update the level meter every 4 frames (80 ms) to keep the UI cheap. */
        private const val LEVEL_EVERY_FRAMES = 4
        private const val STOP_JOIN_MS = 500L

        /** Starts the capture, or restarts it with the latest settings if it is running. */
        fun start(context: Context) {
            val intent = Intent(context, MicCaptureService::class.java).setAction(ACTION_START)
            ContextCompat.startForegroundService(context, intent)
        }

        fun stop(context: Context) {
            val intent = Intent(context, MicCaptureService::class.java).setAction(ACTION_STOP)
            context.startService(intent)
        }
    }
}
