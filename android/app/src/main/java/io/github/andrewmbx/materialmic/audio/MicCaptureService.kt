package io.github.andrewmbx.materialmic.audio

import android.annotation.SuppressLint
import android.app.Notification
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
import android.media.AudioRecordingConfiguration
import android.media.MicrophoneDirection
import android.media.audiofx.AcousticEchoCanceler
import android.media.audiofx.AutomaticGainControl
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import io.github.andrewmbx.materialmic.MainActivity
import io.github.andrewmbx.materialmic.R
import io.github.andrewmbx.materialmic.net.LinkClient
import io.github.andrewmbx.materialmic.net.LinkFormat
import io.github.andrewmbx.materialmic.net.LinkPhase
import io.github.andrewmbx.materialmic.net.LinkStatus
import io.github.andrewmbx.materialmic.net.PairedPc
import io.github.andrewmbx.materialmic.net.PairingStore
import io.github.andrewmbx.materialmic.net.label
import io.github.andrewmbx.materialmic.net.WakeListener
import io.github.andrewmbx.materialmic.settings.SettingsHub
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import java.net.InetSocketAddress
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.sqrt

/**
 * Foreground service that captures the microphone and sends it to the paired PC, also while
 * the app is in the background. Starting it again while it runs restarts the capture with the
 * latest saved settings.
 *
 * With "ready" turned on it also waits quietly (no recording) for a paired PC to ask for a
 * connection, and goes back to waiting when the capture ends.
 */
class MicCaptureService : Service() {

    private val mainHandler = Handler(Looper.getMainLooper())
    private var worker: Thread? = null
    private var stopFlag: AtomicBoolean? = null

    @Volatile
    private var generation = 0

    /** Set when the phone refused stereo; cleared when the person turns stereo off. */
    @Volatile
    private var stereoRefused = false

    /** Connection to the paired PC; lives as long as the service, across capture restarts. */
    @Volatile
    private var link: LinkClient? = null
    private var stateJob: Job? = null
    private var wakeListener: WakeListener? = null

    /** Keeps the notification in line with the capture (mute, noise, the PC) while it runs. */
    private var notifyJob: Job? = null
    /** While waiting for the PC: puts the notice in the right (loud or quiet) channel as soon as the choice changes. */
    private var quietJob: Job? = null
    private var giveUpJob: Job? = null

    /** True while the notification is the one of a running capture (not the quiet waiting one). */
    @Volatile
    private var showingCapture = false

    /** True while the service is up only to wait for the PC (no recording). */
    @Volatile
    private var standby = false

    /** The current connection was asked for by the PC, so it ends when the PC says goodbye. */
    @Volatile
    private var wakeStarted = false
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    /** Turns "ready" off when its time limit ends. */
    private val readyExpiry = Runnable {
        SettingsHub.update { it.withReady(false) }
        if (CaptureStatus.state.value.running) updateWakeListener() else shutDown()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent == null) {
            // Android started the service again after it had ended it (memory, the maker's battery
            // rules): go back to waiting for the PC, or say that it could not.
            if (!SettingsHub.settings.value.ready || SettingsHub.settings.value.readyExpired()) {
                shutDown()
                return START_NOT_STICKY
            }
            return if (goStandby()) START_STICKY else START_NOT_STICKY
        }
        when (intent.action) {
            ACTION_QUIT -> {
                SettingsHub.update { it.withReady(false) }
                shutDown()
                return START_NOT_STICKY
            }
            ACTION_MUTE -> {
                // From the notification: only while something is being sent.
                if (showingCapture) LiveControls.setMuted(!LiveControls.state.value.muted)
                return START_NOT_STICKY
            }
            ACTION_NOISE -> {
                if (showingCapture) SettingsHub.update { it.copy(noiseSuppression = !it.noiseSuppression) }
                return START_NOT_STICKY
            }
            ACTION_STOP -> {
                endNow()
                if (SettingsHub.settings.value.ready) goStandby() else shutDown()
                return START_NOT_STICKY
            }
            ACTION_WAKE -> {
                // A PC asked while the app was open. Started as a foreground service, so show the
                // notification first.
                val pc = PairingStore(this).pcs().firstOrNull { it.id == intent?.getStringExtra(EXTRA_PC) }
                val host = intent?.getStringExtra(EXTRA_HOST)
                val port = intent?.getIntExtra(EXTRA_PORT, 0) ?: 0
                try {
                    startInForeground(capturing = true)
                } catch (e: Exception) {
                    shutDown()
                    return START_NOT_STICKY
                }
                if (pc == null || host == null || port !in 1..65535) {
                    if (!CaptureStatus.state.value.running) shutDown()
                    return START_NOT_STICKY
                }
                onWake(pc, InetSocketAddress(host, port))
                return if (SettingsHub.settings.value.ready) START_STICKY else START_NOT_STICKY
            }
            ACTION_STANDBY -> {
                if (!SettingsHub.settings.value.ready) {
                    // Started as a foreground service, so it must show a notification before it ends.
                    if (!CaptureStatus.state.value.running) {
                        try {
                            startInForeground(capturing = false)
                        } catch (e: Exception) {
                            // Nothing to keep.
                        }
                        shutDown()
                    }
                    return START_NOT_STICKY
                }
                if (CaptureStatus.state.value.running) {
                    // Sent from the app's screen or a notice: saying "foreground" again then gives a
                    // service started in the background its microphone back.
                    try {
                        startInForeground(capturing = true)
                    } catch (e: Exception) {
                        // It stays as it was.
                    }
                    updateWakeListener()
                    return START_STICKY
                }
                return if (goStandby()) START_STICKY else START_NOT_STICKY
            }
        }
        wakeStarted = false
        return beginCapture()
    }

    /** Starts (or restarts) the capture and the link to the selected PC. */
    private fun beginCapture(hint: InetSocketAddress? = null): Int {
        standby = false
        CaptureStatus.update { it.copy(errorRes = null) }
        try {
            startInForeground(capturing = true)
        } catch (e: Exception) {
            CaptureStatus.update { it.copy(running = false, errorRes = R.string.error_capture) }
            shutDown()
            return START_NOT_STICKY
        }
        ensureLink(hint)
        startCapture()
        updateWakeListener()
        // While "ready" is on, Android brings the service back (to wait again) if it ends it.
        return if (SettingsHub.settings.value.ready) START_STICKY else START_NOT_STICKY
    }

    /** Waits for the PC without recording. Returns false if it could not start. */
    private fun goStandby(): Boolean {
        standby = true
        wakeStarted = false
        try {
            startInForeground(capturing = false)
        } catch (e: Exception) {
            // Android does not let the microphone service start from the background: tell the person.
            shutDown()
            ReadyReminder.post(this)
            return false
        }
        ReadyReminder.cancel(this)
        CaptureStatus.update { it.copy(running = false, levelL = 0f, levelR = 0f) }
        updateWakeListener()
        return true
    }

    /**
     * Ends the link and the capture for good, telling the PC and the screens first and cleaning up
     * after: the person sees (and the PC shows) "off" at once.
     */
    private fun endNow() {
        CaptureStatus.update { it.copy(running = false, levelL = 0f, levelR = 0f) }
        stopLink()
        stopCapture()
    }

    private fun shutDown() {
        mainHandler.removeCallbacks(readyExpiry)
        showingCapture = false
        quietJob?.cancel()
        quietJob = null
        notifyJob?.cancel()
        notifyJob = null
        giveUpJob?.cancel()
        giveUpJob = null
        endNow()
        wakeListener?.stop()
        wakeListener = null
        standby = false
        CaptureStatus.update { it.copy(running = false, levelL = 0f, levelR = 0f) }
        stopForeground(STOP_FOREGROUND_REMOVE)
        if (!SettingsHub.settings.value.ready) ReadyReminder.cancel(this)
        stopSelf()
    }

    /** Keeps the "ready" listener in line with the setting. */
    private fun updateWakeListener() {
        mainHandler.removeCallbacks(readyExpiry)
        val current = SettingsHub.settings.value
        if (current.ready && current.readyUntil > 0) {
            mainHandler.postDelayed(readyExpiry, (current.readyUntil - System.currentTimeMillis()).coerceAtLeast(0L))
        }
        if (current.ready) {
            if (wakeListener == null) {
                wakeListener = WakeListener(this, PairingStore(this)) { pc, address ->
                    mainHandler.post { onWake(pc, address) }
                }
            }
            try {
                wakeListener?.start()
            } catch (e: Exception) {
                // No network right now; the next start tries again.
            }
        } else {
            wakeListener?.stop()
            wakeListener = null
        }
    }

    /** A paired PC asked for a connection. */
    private fun onWake(pc: PairedPc, address: InetSocketAddress) {
        if (link?.pcId == pc.id && LinkStatus.state.value.phase == LinkPhase.CONNECTED) return
        PairingStore(this).select(pc.id)
        wakeStarted = true
        try {
            startInForeground(capturing = true)
        } catch (e: Exception) {
            // Android refused to start recording from the background.
            SilencedNotice.post(this)
            return
        }
        standby = false
        stopLink()
        ensureLink(address)
        startCapture()
    }

    private val batteryWatch by lazy { BatteryWatch(this) { CaptureStatus.state.value.running } }

    override fun onDestroy() {
        batteryWatch.stop()
        wakeListener?.stop()
        stopCapture()
        stopLink()
        scope.cancel()
        super.onDestroy()
    }

    private fun startInForeground(capturing: Boolean) {
        val manager = getSystemService(NotificationManager::class.java)
        // Default importance, kept silent: an icon in the status bar, and it never pops up over the screen
        // (lowering the importance of an existing channel is allowed).
        manager.deleteNotificationChannel("capture")
        manager.deleteNotificationChannel("waiting")
        // The quiet waiting notice has a channel of its own (importance cannot change once a channel exists), used
        // only when the person asks for it: the lowest importance, so no icon in the status bar.
        for ((id, name, importance) in listOf(
            Triple(CHANNEL_ID, getString(R.string.notification_channel_name), NotificationManager.IMPORTANCE_DEFAULT),
            Triple(CHANNEL_WAITING, getString(R.string.notification_channel_waiting), NotificationManager.IMPORTANCE_DEFAULT),
            Triple(CHANNEL_WAITING_QUIET, getString(R.string.notification_channel_waiting_quiet), NotificationManager.IMPORTANCE_MIN),
        )) {
            manager.createNotificationChannel(
                NotificationChannel(id, name, importance).apply {
                    setSound(null, null)
                    enableVibration(false)
                    enableLights(false)
                    setShowBadge(false)
                },
            )
        }
        showingCapture = capturing
        startForeground(NOTIFICATION_ID, buildNotification(capturing), ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)
        if (capturing) {
            quietJob?.cancel()
            quietJob = null
            watchNotification()
            watchGiveUp()
        } else {
            if (quietJob == null) {
                // Changing the "quieter notice" choice in Settings does not start the service again, so the
                // service itself watches it and moves the notice to the other channel.
                quietJob = scope.launch {
                    SettingsHub.settings.map { it.quietWaiting }.distinctUntilChanged().collectLatest {
                        if (standby && !showingCapture) {
                            getSystemService(NotificationManager::class.java)
                                .notify(NOTIFICATION_ID, buildNotification(false))
                        }
                    }
                }
            }
            notifyJob?.cancel()
            notifyJob = null
            giveUpJob?.cancel()
            giveUpJob = null
        }
    }

    private fun servicePending(code: Int, action: String): PendingIntent = PendingIntent.getService(
        this,
        code,
        Intent(this, MicCaptureService::class.java).setAction(action),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    /** The notice's own button may start the microphone service from the background (same as the app's Connect). */
    private fun connectPending(): PendingIntent = PendingIntent.getForegroundService(
        this,
        5,
        Intent(this, MicCaptureService::class.java).setAction(ACTION_START),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    /** The notice: quiet while waiting; with the PC's name and quick controls while sending. */
    private fun buildNotification(capturing: Boolean): Notification {
        val openApp = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        if (!capturing) {
            val quiet = SettingsHub.settings.value.quietWaiting
            return NotificationCompat.Builder(this, if (quiet) CHANNEL_WAITING_QUIET else CHANNEL_WAITING)
                // Not the microphone: nothing is being picked up, the phone only waits for the PC.
                .setSmallIcon(R.drawable.ic_ready_notice)
                .setContentTitle(getString(R.string.notification_ready))
                .setContentIntent(openApp)
                .addAction(0, getString(R.string.action_start), connectPending())
                .addAction(0, getString(R.string.action_turn_off), servicePending(2, ACTION_QUIT))
                .setOngoing(true)
                .setSilent(true)
                .setOnlyAlertOnce(true)
                .setShowWhen(false)
                .setPriority(if (quiet) NotificationCompat.PRIORITY_MIN else NotificationCompat.PRIORITY_DEFAULT)
                .setCategory(NotificationCompat.CATEGORY_SERVICE)
                .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
                .build()
        }
        val live = LiveControls.state.value
        val noise = SettingsHub.settings.value.noiseSuppression
        val link = LinkStatus.state.value
        val connected = link.pcName != null && link.phase == LinkPhase.CONNECTED
        val searching = link.pcName != null && link.phase != LinkPhase.OFF && !connected
        // Muted is only said while connected: a phone that is not connected is not sending anything.
        val muted = live.muted && connected
        // One line for each thing the phone can be doing, so the notice always says what is true now.
        val title = when {
            connected -> getString(R.string.link_connected, link.pcName)
            searching -> getString(R.string.link_searching, link.pcName)
            else -> getString(R.string.notification_title)
        }
        val text = when {
            searching -> getString(R.string.notification_waiting_pc)
            !connected -> getString(R.string.notification_not_connected)
            muted -> getString(R.string.control_muted)
            else -> getString(R.string.notification_live) + link.via?.let { " · " + getString(it.label) }.orEmpty()
        }
        val builder = NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(if (muted) R.drawable.ic_mic_off else R.drawable.ic_mic)
            .setContentTitle(title)
            .setContentText(text)
            .setContentIntent(openApp)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setShowWhen(false)
            .setPriority(NotificationCompat.PRIORITY_DEFAULT)
            .setCategory(NotificationCompat.CATEGORY_SERVICE)
            .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
        if (!connected) {
            // Nothing is being sent: only a way out.
            builder.addAction(0, getString(if (searching) R.string.action_cancel else R.string.action_stop), servicePending(1, ACTION_STOP))
        } else {
            builder
                .addAction(0, getString(if (live.muted) R.string.action_unmute else R.string.control_mute), servicePending(3, ACTION_MUTE))
                .addAction(0, getString(if (noise) R.string.action_noise_on else R.string.action_noise_off), servicePending(4, ACTION_NOISE))
                .addAction(0, getString(R.string.action_stop), servicePending(1, ACTION_STOP))
        }
        return builder.build()
    }

    /**
     * Looking for the PC does not go on forever: after a while without finding it, the capture stops
     * and the screen is told why (it shows the problem and the orb shakes).
     */
    private fun watchGiveUp() {
        if (giveUpJob != null) return
        giveUpJob = scope.launch {
            combine(
                LinkStatus.state.map { it.phase == LinkPhase.CONNECTED }.distinctUntilChanged(),
                CaptureStatus.state.map { it.running }.distinctUntilChanged(),
            ) { connected, running -> running && !connected }
                .distinctUntilChanged()
                .collectLatest { waiting ->
                    if (waiting) {
                        // Bluetooth is tried after the others, and is slow to say no.
                        delay(if (SettingsHub.settings.value.bluetooth) GIVE_UP_BT_MS else GIVE_UP_MS)
                        mainHandler.post { giveUp() }
                    }
                }
        }
    }

    private fun giveUp() {
        if (!CaptureStatus.state.value.running || LinkStatus.state.value.phase == LinkPhase.CONNECTED) return
        CaptureStatus.update { it.copy(errorRes = R.string.link_not_found) }
        endNow()
        if (SettingsHub.settings.value.ready) goStandby() else shutDown()
    }

    /** Posts the notice again whenever mute, noise suppression or the connection changes. */
    private fun watchNotification() {
        if (notifyJob != null) return
        batteryWatch.start()
        notifyJob = scope.launch {
            combine(
                // Only mute shows in the notice; the volume moves many times a second while dragging.
                LiveControls.state.map { it.muted }.distinctUntilChanged(),
                SettingsHub.settings,
                LinkStatus.state,
                CaptureStatus.state.map { it.running }.distinctUntilChanged(),
            ) { _, _, _, _ -> }
                .collect {
                    // On the main thread, so it cannot come back after the service took it down.
                    mainHandler.post {
                        if (showingCapture) {
                            getSystemService(NotificationManager::class.java).notify(NOTIFICATION_ID, buildNotification(true))
                        }
                    }
                }
        }
    }

    private fun startCapture() {
        // A new generation first: the capture being replaced then leaves the status alone, so the
        // screens do not see the microphone turn off and on again.
        val id = ++generation
        stopCapture()
        val settings = SettingsHub.settings.value
        val stop = AtomicBoolean(false)
        stopFlag = stop
        worker = Thread({
            var current = settings
            while (!stop.get()) {
                val paused = runCapture(current, stop, id)
                if (!paused) break
                // Nothing needs the microphone now; wait until something does.
                while (!stop.get() && !shouldRecord(muted = LiveControls.state.value.muted, mutedLong = true)) {
                    try {
                        Thread.sleep(IDLE_POLL_MS)
                    } catch (e: InterruptedException) {
                        return@Thread
                    }
                }
                current = SettingsHub.settings.value
            }
        }, "MaterialMic-capture").also { it.start() }
    }

    /** Connects to the paired PC (if any) and keeps its copy of the settings up to date. */
    private fun ensureLink(hint: InetSocketAddress? = null) {
        val store = PairingStore(this)
        val pc = store.selected()
        if (pc == null) {
            stopLink()
            return
        }
        val format = desiredFormat()
        if (link?.pcId == pc.id && link?.format == format) return
        // Changing the way audio is sent starts a new link; it goes straight to the same address
        // instead of searching the network again (which can take long, or fail).
        val where = hint ?: link?.takeIf { it.pcId == pc.id }?.address
        val sameBefore = link?.pcId == pc.id
        // Same PC: only the way the audio is sent changes, so it should not look disconnected.
        if (sameBefore) LinkStatus.hold(RESTART_HOLD_MS)
        stopLink(restart = sameBefore)
        val bluetooth = { SettingsHub.settings.value.bluetooth }
        val client = LinkClient(this, pc, store, format, ::buildState, ::applyRemoteSet, where, bluetooth) { byUser ->
            // The PC closed on purpose. If the person pressed Disconnect there, or the PC had called
            // us, stop and go back to waiting for the next call (or switch off).
            if (byUser || (wakeStarted && SettingsHub.settings.value.ready)) {
                mainHandler.post {
                    endNow()
                    if (SettingsHub.settings.value.ready) goStandby() else shutDown()
                }
            }
        }
        link = client
        client.start()
        stateJob = scope.launch {
            combine(SettingsHub.settings, LiveControls.state) { _, _ -> }
                .conflate()
                .collect {
                    if (!SettingsHub.settings.value.stereo) stereoRefused = false
                    link?.pushState()
                    link?.checkBluetooth()
                    // Stereo or raw audio changed: the stream must be set up again.
                    if (desiredFormat() != link?.format) mainHandler.post { restartAll() }
                    delay(STATE_PUSH_GAP_MS)
                }
        }
    }

    private fun desiredFormat(): LinkFormat {
        val settings = SettingsHub.settings.value
        return LinkFormat(channels = if (settings.stereo && !stereoRefused) 2 else 1, raw = settings.lowLatency, bitrateKbps = settings.bitrateKbps)
    }

    /** Sets up the link and the capture again, e.g. after stereo or raw audio changed. */
    private fun restartAll() {
        if (standby) return
        ensureLink()
        startCapture()
    }

    private fun stopLink(restart: Boolean = false) {
        stateJob?.cancel()
        stateJob = null
        link?.stop(restart)
        link = null
    }

    private fun buildState(): JSONObject {
        val settings = SettingsHub.settings.value
        val live = LiveControls.state.value
        val mics = JSONArray()
        AudioInputs.list(this).forEach { mics.put(JSONObject().put("id", it.id).put("label", it.label)) }
        return JSONObject()
            .put("muted", live.muted)
            .put("muted_at", live.mutedAt)
            .put("volume", live.volume.toDouble())
            // With noise suppression on (done on the PC) the PC also sets the volume, after it: the
            // cleaner works worse on a sound that was made quiet first (it takes the voice for noise).
            .put("pc_volume", settings.noiseSuppression)
            .put("echo", settings.echoCancellation)
            .put("noise", settings.noiseSuppression)
            .put("gain", settings.autoGain)
            .put("stereo", settings.stereo)
            .put("low_latency", settings.lowLatency)
            .put("bitrate", settings.bitrateKbps)
            .put(
                "can",
                JSONObject()
                    .put("echo", AcousticEchoCanceler.isAvailable())
                    .put("gain", AutomaticGainControl.isAvailable())
                    .put("stereo", AudioInputs.builtInMicCount(this) >= 2),
            )
            .put("mic", settings.deviceId ?: JSONObject.NULL)
            .put("mics", mics)
    }

    /** The PC asked to change something. Runs on the link's reader thread. */
    private fun applyRemoteSet(message: JSONObject) {
        if (message.has("muted")) {
            // A change the PC made while no phone was here has its time ("at"); if the phone was
            // changed after that, the phone's stays. A change made now has no time.
            val at = message.optLong("at", 0L)
            if (at == 0L || at > LiveControls.state.value.mutedAt) {
                LiveControls.setMuted(message.optBoolean("muted"), if (at == 0L) System.currentTimeMillis() else at)
            }
        }
        if (message.has("volume")) {
            val volume = message.optDouble("volume", 1.0).toFloat()
            LiveControls.setVolume(volume)
            SettingsHub.saveVolume(LiveControls.state.value.volume)
        }
        val before = SettingsHub.settings.value
        SettingsHub.update {
            var next = it
            if (message.has("echo")) next = next.copy(echoCancellation = message.optBoolean("echo"))
            if (message.has("noise")) next = next.copy(noiseSuppression = message.optBoolean("noise"))
            if (message.has("gain")) next = next.copy(autoGain = message.optBoolean("gain"))
            if (message.has("stereo")) next = next.copy(stereo = message.optBoolean("stereo"))
            if (message.has("low_latency")) next = next.copy(lowLatency = message.optBoolean("low_latency"))
            if (message.has("bitrate")) next = next.copy(bitrateKbps = message.optInt("bitrate").coerceIn(0, 512))
            if (message.has("mic")) {
                next = next.copy(deviceId = if (message.isNull("mic")) null else message.optInt("mic"))
            }
            next
        }
        // Echo, gain, stereo and microphone choices only take effect when the capture restarts;
        // noise suppression (done on the PC) does not need that, so it never interrupts the sound.
        if (SettingsHub.settings.value.needsRestartFrom(before)) mainHandler.post { restartAll() }
        link?.pushState()
    }

    /** When the capture was last asked to stop (for the note on how long the microphone took to free). */
    @Volatile
    private var stopAskedAt = 0L

    private fun stopCapture() {
        if (stopFlag != null) stopAskedAt = android.os.SystemClock.elapsedRealtime()
        stopFlag?.set(true)
        worker?.join(STOP_JOIN_MS)
        worker = null
        stopFlag = null
    }

    /** Which Android source to record from. The phone's call processing is what makes echo and gain work. */
    private fun effectiveSource(settings: MicSettings, stereo: Boolean): SourceOption = when {
        stereo -> if (settings.source == SourceOption.MIC) SourceOption.CAMCORDER else settings.source
        settings.source == SourceOption.MIC && (settings.echoCancellation || settings.autoGain) ->
            SourceOption.VOICE_COMMUNICATION
        else -> settings.source
    }

    /**
     * Whether the microphone is needed now. Not while it is muted for a while (a short mute keeps it
     * on, so unmuting is instant), and, with a PC paired, not while nothing is connected unless the
     * app's screen is open (then it shows the level).
     */
    private fun shouldRecord(muted: Boolean, mutedLong: Boolean): Boolean {
        if (muted && mutedLong) return false
        if (link != null && LinkStatus.state.value.phase != LinkPhase.CONNECTED && !AppForeground.visible) return false
        return true
    }

    private val silencedWatch = object : AudioManager.AudioRecordingCallback() {
        override fun onRecordingConfigChanged(configs: MutableList<AudioRecordingConfiguration>) {
            checkSilenced(configs.firstOrNull())
        }
    }

    private fun checkSilenced(config: AudioRecordingConfiguration?) {
        if (config == null) return
        // Only when a PC is listening: without one there is nothing missing.
        if (config.isClientSilenced && LinkStatus.state.value.phase == LinkPhase.CONNECTED) {
            SilencedNotice.post(this)
        } else if (!config.isClientSilenced) {
            SilencedNotice.cancel(this)
        }
    }

    /** Records until stopped. Returns true if it only paused because nothing needs the microphone. */
    @SuppressLint("MissingPermission")
    private fun runCapture(settings: MicSettings, stop: AtomicBoolean, id: Int): Boolean {
        var paused = false
        var record: AudioRecord? = null
        var echo: AcousticEchoCanceler? = null
        var gain: AutomaticGainControl? = null
        val wantStereo = settings.stereo && !stereoRefused
        try {
            val channels = if (wantStereo) 2 else 1
            val mask = if (wantStereo) AudioFormat.CHANNEL_IN_STEREO else AudioFormat.CHANNEL_IN_MONO
            val format = AudioFormat.Builder()
                .setEncoding(ENCODING)
                .setSampleRate(SAMPLE_RATE)
                .setChannelMask(mask)
                .build()
            val minBuffer = AudioRecord.getMinBufferSize(SAMPLE_RATE, mask, ENCODING)
            check(minBuffer > 0) { "Unsupported audio parameters" }
            val source = effectiveSource(settings, wantStereo)

            val created = try {
                AudioRecord.Builder()
                    .setAudioSource(source.androidSource)
                    .setAudioFormat(format)
                    .setBufferSizeInBytes(maxOf(minBuffer, FRAME_SAMPLES * 2 * channels * BUFFER_FRAMES))
                    .build()
            } catch (e: Exception) {
                if (wantStereo) refuseStereo(id)
                throw e
            }
            record = created
            if (created.state != AudioRecord.STATE_INITIALIZED) {
                if (wantStereo) refuseStereo(id)
                error("AudioRecord not initialized")
            }

            applyRouting(created, settings)

            // Echo and gain only for mono: the phone's call processing is a mono pipeline.
            val session = created.audioSessionId
            val callSource = source == SourceOption.VOICE_COMMUNICATION
            if (!wantStereo && AcousticEchoCanceler.isAvailable() && (settings.echoCancellation || callSource)) {
                echo = AcousticEchoCanceler.create(session)?.also { it.enabled = settings.echoCancellation }
            }
            if (!wantStereo && AutomaticGainControl.isAvailable() && (settings.autoGain || callSource)) {
                gain = AutomaticGainControl.create(session)?.also { it.enabled = settings.autoGain }
            }

            // Android says so when it hands this recording only silence.
            created.registerAudioRecordingCallback(mainExecutor, silencedWatch)
            created.startRecording()
            mainHandler.postDelayed({ if (id == generation) checkSilenced(created.activeRecordingConfiguration) }, SILENCE_CHECK_MS)
            val activeEcho = settings.echoCancellation && (callSource || echo?.enabled == true)
            val activeGain = settings.autoGain && (callSource || gain?.enabled == true)
            if (id == generation) {
                CaptureStatus.update {
                    CaptureState(
                        running = true,
                        stereo = wantStereo,
                        stereoRefused = stereoRefused,
                        echoActive = activeEcho && !wantStereo,
                        gainActive = activeGain && !wantStereo,
                    )
                }
            }

            // Low latency sends 480 samples at a time (10 ms mono, 5 ms stereo); otherwise 20 ms.
            val buffer = ShortArray(if (settings.lowLatency) RAW_FRAME_SAMPLES else FRAME_SAMPLES * channels)
            val levelEvery = (LEVEL_EVERY_MS * SAMPLE_RATE / 1000 * channels / buffer.size).coerceAtLeast(1)
            val meter = LevelMeter(channels)
            var frames = 0
            var mutedAt = 0L
            while (!stop.get()) {
                val muted = LiveControls.state.value.muted
                val now = System.currentTimeMillis()
                if (!muted) mutedAt = 0L else if (mutedAt == 0L) mutedAt = now
                if (!shouldRecord(muted, muted && now - mutedAt > MUTE_GRACE_MS)) {
                    paused = true
                    break
                }
                val read = created.read(buffer, 0, buffer.size)
                check(read >= 0) { "AudioRecord.read failed: $read" }
                frames++
                applyLiveControls(buffer, read)
                link?.sendFrame(buffer, read)
                if (read > 0 && frames % levelEvery == 0 && id == generation) {
                    meter.update(buffer, read)
                    CaptureStatus.update {
                        it.copy(
                            levelL = meter.levelL,
                            levelR = meter.levelR,
                            stereoIdentical = wantStereo && meter.identical,
                        )
                    }
                }
            }
        } catch (e: Exception) {
            if (id == generation && !(wantStereo && stereoRefused)) {
                CaptureStatus.update { it.copy(errorRes = R.string.error_capture) }
            }
        } finally {
            // Stop recording first (the microphone is free at once), then let go of the effects.
            record?.let {
                it.unregisterAudioRecordingCallback(silencedWatch)
                SilencedNotice.cancel(this)
                try {
                    it.stop()
                } catch (e: IllegalStateException) {
                    // Already stopped or never started.
                }
            }
            val recordingStoppedAt = android.os.SystemClock.elapsedRealtime()
            echo?.release()
            gain?.release()
            record?.release()
            if (stop.get() && stopAskedAt != 0L) {
                io.github.andrewmbx.materialmic.net.Diag.mic =
                    "recording stopped ${recordingStoppedAt - stopAskedAt} ms after stop was asked, " +
                        "released ${android.os.SystemClock.elapsedRealtime() - stopAskedAt} ms"
            }
            if (id == generation) {
                CaptureStatus.update {
                    it.copy(
                        // Paused is still "on" for the person: it comes back by itself.
                        running = paused,
                        levelL = 0f,
                        levelR = 0f,
                        echoActive = false,
                        gainActive = false,
                    )
                }
                // The loop ended by itself (an error), so shut the service down,
                // unless it only needs to restart in mono.
                if (!paused && !stop.get() && !(wantStereo && stereoRefused)) {
                    mainHandler.post {
                        if (id != generation) return@post
                        stopLink()
                        if (SettingsHub.settings.value.ready) goStandby() else shutDown()
                    }
                }
            }
        }
        return paused
    }

    /** The phone cannot record stereo: remember it and restart the capture in mono. */
    private fun refuseStereo(id: Int) {
        if (id != generation) return
        stereoRefused = true
        mainHandler.post { restartAll() }
    }

    /** Peak levels per side, and whether both sides carry the very same sound. */
    private class LevelMeter(private val channels: Int) {
        var levelL = 0f
        var levelR = 0f
        var identical = false
        private var identicalBlocks = 0

        fun update(buffer: ShortArray, count: Int) {
            var peakL = 0
            var peakR = 0
            var difference = 0L
            var energy = 0L
            if (channels == 2) {
                var i = 0
                while (i + 1 < count) {
                    val l = buffer[i].toInt()
                    val r = buffer[i + 1].toInt()
                    peakL = maxOf(peakL, abs(l))
                    peakR = maxOf(peakR, abs(r))
                    difference += abs(l - r)
                    energy += abs(l) + abs(r)
                    i += 2
                }
            } else {
                for (i in 0 until count) peakL = maxOf(peakL, abs(buffer[i].toInt()))
                peakR = peakL
            }
            // The square root makes the meter react more like the ear does.
            levelL = sqrt(peakL / 32768f).coerceIn(0f, 1f)
            levelR = sqrt(peakR / 32768f).coerceIn(0f, 1f)
            if (channels == 2 && max(peakL, peakR) > 800) {
                identicalBlocks = if (difference * 50 < energy) identicalBlocks + 1 else 0
                identical = identicalBlocks >= IDENTICAL_BLOCKS
            } else if (channels == 2 && max(peakL, peakR) <= 800) {
                // Too quiet to judge: keep the previous verdict.
            } else {
                identical = false
            }
        }

        private companion object {
            /** About a second of sound with no difference between the sides. */
            const val IDENTICAL_BLOCKS = 12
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
        } else if (live.volume < 1f && !SettingsHub.settings.value.noiseSuppression) {
            val factor = live.volume
            for (i in 0 until count) {
                buffer[i] = (buffer[i] * factor).toInt()
                    .coerceIn(Short.MIN_VALUE.toInt(), Short.MAX_VALUE.toInt())
                    .toShort()
            }
        }
    }

    companion object {
        /** How long a quick restart of the link may take before the screens show it as lost. */
        private const val RESTART_HOLD_MS = 6_000L
        /** How long it looks for the PC before it gives up. */
        private const val GIVE_UP_MS = 20_000L
        private const val GIVE_UP_BT_MS = 35_000L
        private const val ACTION_START = "io.github.andrewmbx.materialmic.action.START"
        private const val ACTION_STANDBY = "io.github.andrewmbx.materialmic.action.STANDBY"
        private const val ACTION_WAKE = "io.github.andrewmbx.materialmic.action.WAKE"
        private const val EXTRA_PC = "pc"
        private const val EXTRA_HOST = "host"
        private const val EXTRA_PORT = "port"
        private const val ACTION_QUIT = "io.github.andrewmbx.materialmic.action.QUIT"
        private const val ACTION_STOP = "io.github.andrewmbx.materialmic.action.STOP"
        private const val ACTION_MUTE = "io.github.andrewmbx.materialmic.action.MUTE"
        private const val ACTION_NOISE = "io.github.andrewmbx.materialmic.action.NOISE"
        private const val CHANNEL_ID = "capture_high"
        private const val CHANNEL_WAITING = "waiting_high"
        private const val CHANNEL_WAITING_QUIET = "waiting_quiet"
        private const val NOTIFICATION_ID = 1

        private const val SAMPLE_RATE = 48_000
        private const val CHANNEL_MASK = AudioFormat.CHANNEL_IN_MONO
        private const val ENCODING = AudioFormat.ENCODING_PCM_16BIT

        /** 20 ms of mono audio at 48 kHz. */
        private const val FRAME_SAMPLES = SAMPLE_RATE / 50
        private const val BUFFER_FRAMES = 4

        /** Samples in one low-latency packet, all channels. */
        private const val RAW_FRAME_SAMPLES = 480

        /** Update the level meter about every 80 ms to keep the UI cheap. */
        private const val LEVEL_EVERY_MS = 80
        private const val STOP_JOIN_MS = 500L
        private const val SILENCE_CHECK_MS = 2_000L

        /** A mute shorter than this keeps the microphone on, so unmuting is instant. */
        private const val MUTE_GRACE_MS = 12_000L
        private const val IDLE_POLL_MS = 150L
        private const val STATE_PUSH_GAP_MS = 150L

        /** Starts the capture, or restarts it with the latest settings if it is running. */
        fun start(context: Context) {
            val intent = Intent(context, MicCaptureService::class.java).setAction(ACTION_START)
            ContextCompat.startForegroundService(context, intent)
        }

        /** A paired PC asked this phone to connect (the app is open). */
        fun wake(context: Context, pcId: String, host: String, port: Int) {
            val intent = Intent(context, MicCaptureService::class.java).setAction(ACTION_WAKE)
                .putExtra(EXTRA_PC, pcId).putExtra(EXTRA_HOST, host).putExtra(EXTRA_PORT, port)
            try {
                ContextCompat.startForegroundService(context, intent)
            } catch (e: Exception) {
                // The app is not in a state where Android lets it start the microphone.
            }
        }

        /** Starts waiting for the PC (when "ready" is on), or stops waiting (when it is off). */
        fun standby(context: Context) {
            ContextCompat.startForegroundService(context, standbyIntent(context))
        }

        fun standbyIntent(context: Context): Intent =
            Intent(context, MicCaptureService::class.java).setAction(ACTION_STANDBY)

        fun stopIntent(context: Context): Intent = Intent(context, MicCaptureService::class.java).setAction(ACTION_STOP)

        fun stop(context: Context) {
            val intent = stopIntent(context)
            context.startService(intent)
        }
    }
}
