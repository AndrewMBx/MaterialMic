package io.github.andrewmbx.materialmic.net

import android.annotation.SuppressLint
import android.bluetooth.BluetoothDevice
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.wifi.WifiManager
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import androidx.core.content.ContextCompat
import io.github.andrewmbx.materialmic.audio.PcFx
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONObject
import java.io.Closeable
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress
import java.net.InetSocketAddress

enum class LinkPhase { OFF, SEARCHING, CONNECTING, CONNECTED }

/** Which way a connection goes. */
enum class LinkVia { WIFI, USB, BLUETOOTH }

data class LinkState(
    val phase: LinkPhase = LinkPhase.OFF,
    val pcName: String? = null,
    /** Which paired PC this is about (the name can be changed, the id cannot). */
    val pcId: String? = null,
    /** Only while connected. */
    val via: LinkVia? = null,
)

/** What the screens show about the connection to the PC. */
object LinkStatus {
    private val _state = MutableStateFlow(LinkState())
    val state: StateFlow<LinkState> = _state.asStateFlow()
    private val handler = Handler(Looper.getMainLooper())
    private var holdToken = 0
    private var held = false
    private var pending: LinkState? = null

    @Synchronized
    fun set(state: LinkState) {
        if (held && state.phase != LinkPhase.CONNECTED) {
            // A quick restart is going on: keep showing "connected" and remember what is true.
            pending = state
            return
        }
        held = false
        pending = null
        _state.value = state
    }

    /**
     * Keeps showing the connection as it is for a moment while it is set up again (e.g. when the
     * audio format changes). If it is not back by then, shows what is really going on.
     */
    /** Back to "not connected" right away, whatever was being held. */
    @Synchronized
    fun reset() {
        held = false
        pending = null
        holdToken++
        _state.value = LinkState()
    }

    @Synchronized
    fun hold(millis: Long) {
        if (_state.value.phase != LinkPhase.CONNECTED) return
        held = true
        val token = ++holdToken
        handler.postDelayed({ release(token) }, millis)
    }

    @Synchronized
    private fun release(token: Int) {
        if (token != holdToken || !held) return
        held = false
        pending?.let { _state.value = it }
        pending = null
    }
}

/** How the link is doing, as the PC tells it about once a second (null: not connected). */
data class LinkInfo(val delayMs: Int, val lost: Long, val jitterMs: Float)

object LinkInfoStatus {
    private val _state = MutableStateFlow<LinkInfo?>(null)
    val state: StateFlow<LinkInfo?> = _state.asStateFlow()

    fun update(message: JSONObject) {
        _state.value = LinkInfo(
            delayMs = message.optInt("delay_ms"),
            lost = message.optLong("lost"),
            jitterMs = message.optDouble("jitter", 0.0).toFloat(),
        )
    }

    fun clear() {
        _state.value = null
    }
}

/** Small notes the phone passes to the PC's connection log, to help find problems. */
object Diag {
    /** How long the microphone took to be released the last time it was stopped. */
    @Volatile var mic: String = ""
}

/** How the audio is sent: mono or stereo, Opus (at this bitrate, 0 = automatic) or raw samples. */
data class LinkFormat(val channels: Int, val raw: Boolean, val bitrateKbps: Int = 0)

/** An open stream to the PC, before the handshake. */
private class Pipe(
    val via: LinkVia,
    val input: InputStream,
    val output: OutputStream,
    val socket: Closeable,
    /** Where it goes (not for Bluetooth). */
    val address: InetSocketAddress? = null,
    val bluetooth: String? = null,
    /** Says that nothing more will be sent, where the transport can. */
    val endOutput: () -> Unit = {},
)

/**
 * Keeps a connection to one paired PC: finds it, connects, sends the audio and keeps the
 * settings in sync. If the link drops it tries again by itself. A USB tether comes first, then
 * Wi-Fi, then Bluetooth (if turned on).
 */
class LinkClient(
    private val context: Context,
    private val pc: PairedPc,
    private val store: PairingStore,
    val format: LinkFormat,
    /** Builds the full `state` message for the PC. */
    private val buildState: () -> JSONObject,
    /** Called when the PC asks to change settings (`set` message). */
    private val onSet: (JSONObject) -> Unit,
    /** Where the PC is, if it just told us (a wake-up call); skips the search. */
    hint: InetSocketAddress? = null,
    /** The person's Bluetooth switch. */
    private val useBluetooth: () -> Boolean = { false },
    /** The PC said goodbye on purpose. */
    private val onBye: (byUser: Boolean) -> Unit = {},
) {
    val pcId: String get() = pc.id

    /** Where the PC was last reached; a new link to the same PC starts from here. */
    val address: InetSocketAddress? get() = lastAddress

    @Volatile private var stopped = false
    @Volatile private var connection: Connection? = null
    @Volatile private var lastAddress: InetSocketAddress? = hint ?: store.lastAddress(pc.id)
    /** The address came from memory, not from a search or a call: if it fails once, search again. */
    private var remembered = hint == null && lastAddress != null
    private var failures = 0
    /** The socket still being set up, so that stopping can close it (it may be blocked). */
    @Volatile private var pending: Closeable? = null
    private val watchdogs = Handler(Looper.getMainLooper())

    /** The USB search is not repeated before this; the pause grows while it finds nothing. */
    @Volatile private var nextUsbScan = 0L
    @Volatile private var usbPause = 0L
    private var probe: Thread? = null
    private var tetherWatched = false
    private val tether = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) = tetherChanged()
    }

    private var thread: Thread? = null
    /** The last link was up for a while: try again at once instead of waiting. */
    @Volatile private var quickRetry = false

    /** What the phone is doing, noted when a link ends (screen, battery saving, network). */
    private fun situation(): String = try {
        val app = context.applicationContext
        val power = app.getSystemService(PowerManager::class.java)
        val cm = app.getSystemService(ConnectivityManager::class.java)
        val caps = cm?.getNetworkCapabilities(cm.activeNetwork)
        val net = when {
            caps == null -> "none"
            caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> "wifi"
            caps.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> "cell"
            else -> "other"
        }
        val validated = caps?.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED) == true
        "screen=${if (power?.isInteractive == true) "on" else "off"} doze=${power?.isDeviceIdleMode == true}" +
            " saver=${power?.isPowerSaveMode == true} unrestricted=${power?.isIgnoringBatteryOptimizations(context.packageName) == true}" +
            " net=$net/${if (validated) "ok" else "unvalidated"} datasaver=${cm?.restrictBackgroundStatus}" +
            " lan=[${Lan.recent()}]"
    } catch (e: Exception) {
        "?"
    }

    /**
     * Keeps the processor awake while the link is up. Without it, turning the screen off lets the
     * phone sleep, the connection goes quiet for seconds and it looks dead when the screen comes on.
     */
    private val cpuLock: PowerManager.WakeLock? = context.applicationContext
        .getSystemService(PowerManager::class.java)
        ?.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "MaterialMic:link")
        ?.also { it.setReferenceCounted(false) }

    private var lanHeld = false

    fun start() {
        if (!lanHeld) {
            lanHeld = true
            Lan.acquire(context)
        }
        try {
            cpuLock?.acquire()
        } catch (e: Exception) {
            // Not allowed here: carry on without it.
        }
        thread = Thread({ run() }, "MaterialMic-link").also { it.start() }
        try {
            // A protected broadcast (only the system sends it), from the network stack's own process.
            ContextCompat.registerReceiver(
                context.applicationContext,
                tether,
                IntentFilter(ACTION_TETHER_CHANGED),
                ContextCompat.RECEIVER_EXPORTED,
            )
            tetherWatched = true
        } catch (e: Exception) {
            // Then a cable is only noticed when the next link starts.
        }
    }

    /** USB tethering went on or off: move to the cable, or give up on it, without waiting. */
    private fun tetherChanged() {
        nextUsbScan = 0L
        usbPause = 0L
        if (stopped || probe?.isAlive == true) return
        probe = Thread({
            try {
                // The PC takes a few seconds to get its address on a new cable: a few looks, no more.
                for (wait in USB_PROBE_WAITS) {
                    Thread.sleep(wait)
                    val conn = connection ?: break
                    if (stopped) break
                    val ifaces = UsbTether.interfaces()
                    if (conn.via == LinkVia.USB) {
                        if (ifaces.isEmpty()) {
                            conn.close()
                            break
                        }
                    } else if (ifaces.isNotEmpty()) {
                        val port = store.lastAddress(pc.id)?.port ?: break
                        if (UsbTether.scan(port, ifaces).isNotEmpty()) {
                            nextUsbScan = 0L
                            conn.switchOver()
                            break
                        }
                    }
                }
            } catch (e: InterruptedException) {
                // The link stopped.
            }
        }, "MaterialMic-usb").also { it.start() }
    }

    /** The Bluetooth switch may have been turned off while connected that way. */
    fun checkBluetooth() {
        if (!useBluetooth()) connection?.takeIf { it.via == LinkVia.BLUETOOTH }?.switchOver()
    }

    fun stop(restart: Boolean = false) {
        if (lanHeld) {
            lanHeld = false
            Lan.release(context)
        }
        try {
            if (cpuLock?.isHeld == true) cpuLock.release()
        } catch (e: Exception) {
            // Already released.
        }
        // Say goodbye first, on purpose, so the PC drops us from its screen at once and knows it
        // was meant (a connection that just closes is shown for a few seconds in case it returns).
        // `stopped` is set only after, or the link's own loop could close the connection first.
        val conn = connection
        if (conn == null) {
            lastDrop = "stop(restart=$restart): not connected at that moment | ${situation()}"
        } else {
            // Android does not allow network calls on the main thread (that is where this is called
            // from), so the goodbye goes out from a short-lived thread of its own.
            val why = if (restart) "restart" else "user"
            Thread({ conn.goodbye(why) }, "MaterialMic-goodbye").also {
                it.start()
                it.join(600)
            }
        }
        stopped = true
        conn?.close()
        closeQuietly(pending)
        thread?.interrupt()
        probe?.interrupt()
        if (tetherWatched) {
            tetherWatched = false
            try {
                context.applicationContext.unregisterReceiver(tether)
            } catch (e: IllegalArgumentException) {
                // Already gone.
            }
        }
        if (restart) {
            // The next link starts right after: wait for this one to be gone.
            thread?.join(1_000)
            LinkStatus.set(LinkState())
        } else {
            // Ending for good: the screens change now, without waiting for the thread to finish.
            LinkStatus.reset()
        }
    }

    /** Sends the current settings to the PC (no-op if not connected). */
    fun pushState() {
        connection?.send(buildState().put("t", "state"))
    }

    /** Called from the capture thread with one frame (20 ms, or 10 ms in low latency). */
    fun sendFrame(pcm: ShortArray, count: Int) {
        connection?.sendAudio(pcm, count)
    }

    private fun run() {
        while (!stopped) {
            try {
                LinkStatus.set(LinkState(LinkPhase.SEARCHING, pc.name, pc.id))
                val computers = if (useBluetooth()) BtLink.candidates(context, store.lastBluetooth(pc.id)) else emptyList()
                val cables = UsbTether.interfaces()
                var linked = cables.isNotEmpty() && tryUsb(cables)
                // With no Wi-Fi (or hotspot) there is nothing to search if there is another way.
                if (!linked && !stopped && ((cables.isEmpty() && computers.isEmpty()) || UsbTether.lanUp())) {
                    linked = tryWifi(if (computers.isEmpty()) DISCOVERY_MS else SHORT_DISCOVERY_MS)
                }
                if (!linked && !stopped) tryBluetooth(computers)
                if (!stopped) Thread.sleep(if (quickRetry) QUICK_RETRY_MS else RETRY_MS)
                quickRetry = false
            } catch (e: InterruptedException) {
                break
            }
        }
    }

    /** Runs one connection to its end. False if it could not be set up. */
    private fun attempt(connect: () -> Unit): Boolean {
        LinkStatus.set(LinkState(LinkPhase.CONNECTING, pc.name, pc.id))
        return try {
            connect()
            true
        } catch (e: InterruptedException) {
            throw e
        } catch (e: Exception) {
            lastDrop = "connect: ${e.javaClass.simpleName} ${e.message.orEmpty()}".take(120)
            false
        }
    }

    /** Looks for the PC on the cable's subnet, at its last known port. */
    private fun tryUsb(cables: List<UsbTether.Iface>): Boolean {
        val known = lastAddress
        val port = (known ?: store.lastAddress(pc.id))?.port ?: return false
        // A wake-up call over the cable already says where the PC is.
        if (known != null && UsbTether.ifaceFor(known, cables) != null && attempt { connectTcp(known) }) return true
        if (stopped || System.currentTimeMillis() < nextUsbScan) return false
        for (address in UsbTether.scan(port, cables)) {
            if (stopped) return false
            if (attempt { connectTcp(address) }) return true
        }
        usbPause = (usbPause * 2).coerceIn(USB_PAUSE_MIN_MS, USB_PAUSE_MAX_MS)
        nextUsbScan = System.currentTimeMillis() + usbPause
        return false
    }

    private fun tryWifi(searchMillis: Long): Boolean {
        lastAddress?.let { address ->
            if (attempt { connectTcp(address) }) return true
            // The PC may have moved (or restarted on another port): a remembered address is
            // dropped at once, a known one after a few failures, and the network is searched.
            if (remembered) {
                remembered = false
                lastAddress = null
            } else if (++failures >= 3) {
                failures = 0
                lastAddress = null
            }
            if (lastAddress != null) return false
        }
        if (stopped) return false
        val found = findPc(searchMillis) ?: return false
        return attempt { connectTcp(found) }
    }

    private fun tryBluetooth(computers: List<BluetoothDevice>): Boolean {
        for (device in computers) {
            if (stopped || !useBluetooth()) return false
            if (attempt { connectBluetooth(device) }) return true
        }
        return false
    }

    /** True if something accepts a connection at `address` (a quick knock; the PC takes it as nothing). */
    private fun answers(address: InetSocketAddress): Boolean = try {
        Lan.tcp().use { it.connect(address, KNOCK_MS) }
        true
    } catch (e: Exception) {
        false
    }

    private fun findPc(searchMillis: Long): InetSocketAddress? {
        // Where the PC was the last time: the receiver keeps its port between runs, so after a restart
        // it is usually still right, and knocking there is much faster than the network search.
        val stored = store.lastAddress(pc.id)
        var nextKnock = 0L
        val discovery = Discovery(context)
        discovery.start()
        // Android's search usually answers in a second or two; if not, ask the network ourselves too.
        val probe = JmdnsProbe(context, pc.id)
        try {
            val begin = System.currentTimeMillis()
            val deadline = begin + searchMillis
            var probing = false
            while (!stopped && System.currentTimeMillis() < deadline) {
                discovery.found.value[pc.id]?.let { return InetSocketAddress(it.host, it.port) }
                probe.found?.let { return it }
                val now = System.currentTimeMillis()
                if (stored != null && now >= nextKnock) {
                    nextKnock = now + KNOCK_EVERY_MS
                    if (answers(stored)) return stored
                }
                if (!probing && System.currentTimeMillis() - begin > 1_500) {
                    probing = true
                    probe.start()
                }
                Thread.sleep(200)
            }
            return null
        } finally {
            discovery.stop()
            probe.stop()
        }
    }

    private fun closeQuietly(socket: Closeable?) {
        try {
            socket?.close()
        } catch (e: Exception) {
            // Already closed.
        }
    }

    /**
     * Sets up [socket] under a time limit: the handshake reads have no timeout of their own (and a
     * Bluetooth socket has none at all), so closing it is what ends a wait. [block] gets the
     * watchdog, to call it off once connected.
     */
    private fun guarded(socket: Closeable, millis: Long, block: (Runnable) -> Unit) {
        val watchdog = Runnable { closeQuietly(socket) }
        pending = socket
        watchdogs.postDelayed(watchdog, millis)
        try {
            socket.use {
                if (stopped) throw InterruptedException()
                block(watchdog)
            }
        } finally {
            watchdogs.removeCallbacks(watchdog)
            pending = null
        }
    }

    private fun connectTcp(address: InetSocketAddress) {
        val cable = UsbTether.ifaceFor(address)
        if (cable == null) Lan.waitReady(1_500)
        val socket = if (cable != null) UsbTether.socket(cable) else Lan.tcp()
        guarded(socket, SETUP_MS) { watchdog ->
            socket.tcpNoDelay = true
            socket.connect(address, if (remembered) REMEMBERED_CONNECT_MS else CONNECT_MS)
            val via = if (cable != null) LinkVia.USB else LinkVia.WIFI
            session(
                Pipe(via, socket.getInputStream(), socket.getOutputStream(), socket, address) { socket.shutdownOutput() },
                watchdog,
            )
        }
    }

    @SuppressLint("MissingPermission")
    private fun connectBluetooth(device: BluetoothDevice) {
        val socket = device.createRfcommSocketToServiceRecord(BtLink.SERVICE)
        guarded(socket, BT_SETUP_MS) { watchdog ->
            socket.connect()
            session(
                Pipe(LinkVia.BLUETOOTH, socket.inputStream, socket.outputStream, socket, bluetooth = device.address),
                watchdog,
            )
        }
    }

    /** The handshake and then the connection itself, the same on every transport. */
    private fun session(pipe: Pipe, watchdog: Runnable) {
        val input = pipe.input
        val output = pipe.output
        val bluetooth = pipe.via == LinkVia.BLUETOOTH

        val nPhone = Crypto.randomBytes(16)
        Wire.write(
            output,
            JSONObject().put("t", "hello").put("v", 1)
                .put("id", store.phoneId).put("name", store.phoneName).put("n", nPhone.toB64())
                .put("prev", (lastDrop + if (Diag.mic.isEmpty()) "" else " | " + Diag.mic).take(400))
                .also { hello ->
                    // Where this phone can be woken from the PC (when it is listening for that).
                    if (!bluetooth) WakeListener.wakePortInUse(store).takeIf { it > 0 }?.let { hello.put("wake", it) }
                },
        )
        val welcome = Wire.read(input)
        check(welcome.optString("t") == "welcome") { welcome.optString("code", "error") }
        check(welcome.optString("id") == pc.id) { "another PC" }
        val keys = Crypto.sessionKeys(pc.key, nPhone, welcome.getString("n").fromB64())
        val seal = Crypto.Sealer(keys.phoneToPc)
        val open = Crypto.Sealer(keys.pcToPhone)

        // Bluetooth carries only Opus, whatever the low latency setting says.
        val raw = format.raw && !bluetooth
        val encoder = if (raw) null else OpusEncoder.create(format.channels, format.bitrateKbps)
        if (bluetooth && encoder == null) throw IOException("no Opus encoder")
        var udp: DatagramSocket? = null
        val conn = try {
            val stream = JSONObject().put("t", "stream").put("codec", if (encoder != null) "opus" else "pcm16")
                .put("channels", format.channels).put("rate", 48_000).put("frame_ms", if (raw) 10 / format.channels else 20)
            if (bluetooth) stream.put("link", "bt")
            Wire.write(output, stream, seal)
            // A first frame that decrypts proves the other side has the pairing key.
            val ready = Wire.read(input, open)
            check(ready.optString("t") == "ready") { "no ready" }

            if (!bluetooth) {
                val address = checkNotNull(pipe.address)
                udp = DatagramSocket().also {
                    if (pipe.via == LinkVia.WIFI) Lan.bind(it)
                    it.connect(InetAddress.getByName(address.hostString), ready.getInt("udp"))
                }
            }
            Connection(pipe, seal, udp, ready.getInt("sid"), Crypto.AudioCipher(keys.audio), encoder, raw)
        } catch (e: Exception) {
            udp?.close()
            encoder?.close()
            throw e
        }
        if (stopped) {
            // Stopped while still setting up: do not show a connection that is no longer wanted.
            conn.close()
            throw InterruptedException()
        }
        watchdogs.removeCallbacks(watchdog)
        // The PC may have been renamed: keep what we show up to date.
        welcome.optString("name").takeIf { it.isNotBlank() }?.let { store.updateName(pc.id, it) }

        // Low latency only works with the screen on; high performance keeps the Wi-Fi awake
        // (no power saving) when the screen is off. Hold both. A cable and Bluetooth need neither.
        val wifiLocks = if (pipe.via != LinkVia.WIFI) {
            emptyList()
        } else {
            val wifi = context.applicationContext.getSystemService(WifiManager::class.java)
            listOfNotNull(
                wifi?.createWifiLock(WifiManager.WIFI_MODE_FULL_LOW_LATENCY, "MaterialMic:link"),
                @Suppress("DEPRECATION")
                wifi?.createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "MaterialMic:link-awake"),
            ).onEach { it.setReferenceCounted(false) }
        }
        connection = conn
        wifiLocks.forEach { it.acquire() }
        LinkStatus.set(LinkState(LinkPhase.CONNECTED, pc.name, pc.id, pipe.via))
        pipe.bluetooth?.let { store.rememberBluetooth(pc.id, it) }
        // Only the Wi-Fi address is kept: a cable's changes, and its port is the same.
        if (pipe.via == LinkVia.WIFI) {
            pipe.address?.let {
                lastAddress = it
                remembered = false
                store.rememberAddress(pc.id, it)
            }
        } else if (pipe.via == LinkVia.USB && lastAddress?.let { UsbTether.ifaceFor(it) } != null) {
            lastAddress = store.lastAddress(pc.id)
            remembered = lastAddress != null
        }
        failures = 0
        usbPause = 0L
        nextUsbScan = 0L
        try {
            conn.send(buildState().put("t", "state"))
            PcFx.attach { conn.send(it) }
            conn.run(input, open)
        } finally {
            PcFx.detach()
            LinkInfoStatus.clear()
            connection = null
            conn.close()
            lastDrop = "${conn.why.ifEmpty { "ended" }} | ${situation()}"
            if (!stopped && !conn.byeReceived) {
                // Dropped by itself: set it up again at once, and keep showing "connected" meanwhile.
                LinkStatus.hold(HOLD_MS)
                quickRetry = System.currentTimeMillis() - conn.startedAt > 1_500
            }
            if (conn.byeReceived && !stopped) {
                // The person disconnected from the PC: stop at once, no searching again.
                if (conn.byeByUser) {
                    stopped = true
                    LinkStatus.reset()
                }
                onBye(conn.byeByUser)
            }
            wifiLocks.forEach { if (it.isHeld) it.release() }
        }
    }

    /** One live connection: control channel plus the audio sender. */
    private inner class Connection(
        private val pipe: Pipe,
        private val seal: Crypto.Sealer,
        /** Null over Bluetooth, where the audio goes in the stream. */
        private val udp: DatagramSocket?,
        private val sid: Int,
        private val audioCipher: Crypto.AudioCipher,
        private val encoder: OpusEncoder?,
        raw: Boolean,
    ) {
        val via: LinkVia get() = pipe.via
        private val writeLock = Any()
        private val audioLock = Any()
        private var counter = 0L
        // Raw audio is sent as it is captured, one short packet at a time (480 samples: 10 ms mono,
        // 5 ms stereo); Opus needs 20 ms.
        private val frameSamples = if (raw) RAW_PACKET_SAMPLES else 960 * format.channels
        /** Gathers Opus frames when the capture reads in shorter pieces (low latency over Bluetooth). */
        private val gathered = ShortArray(frameSamples)
        private var filled = 0
        @Volatile private var closed = false
        @Volatile var byeReceived = false
        @Volatile var byeByUser = false
        @Volatile private var lastHeard = System.currentTimeMillis()
        val startedAt = System.currentTimeMillis()
        private val closeSignal = java.util.concurrent.CountDownLatch(1)
        /** The first reason this connection ended. */
        @Volatile var why = ""
            private set

        private val outbox = if (pipe.via == LinkVia.BLUETOOTH) {
            Outbox(pipe.output) { e ->
                fail("write: ${e.javaClass.simpleName} ${e.message.orEmpty()}")
                close()
            }
        } else {
            null
        }

        private fun fail(reason: String) {
            if (why.isEmpty()) why = reason.take(120)
        }

        fun send(message: JSONObject) {
            try {
                synchronized(writeLock) {
                    if (outbox != null) outbox.control(Wire.frame(message, seal)) else Wire.write(pipe.output, message, seal)
                }
            } catch (e: Exception) {
                fail("write: ${e.javaClass.simpleName} ${e.message.orEmpty()}")
                close()
            }
        }

        fun sendAudio(pcm: ShortArray, count: Int) {
            if (closed) return
            synchronized(audioLock) {
                if (closed) return
                try {
                    if (encoder == null) {
                        if (count != frameSamples) return
                        // Raw audio: one frame is one packet.
                        ship(
                            ByteArray(count * 2).also { bytes ->
                                for (i in 0 until count) {
                                    bytes[2 * i] = pcm[i].toByte()
                                    bytes[2 * i + 1] = (pcm[i].toInt() shr 8).toByte()
                                }
                            },
                        )
                    } else {
                        var taken = 0
                        while (taken < count) {
                            val n = minOf(count - taken, frameSamples - filled)
                            pcm.copyInto(gathered, filled, taken, taken + n)
                            filled += n
                            taken += n
                            if (filled == frameSamples) {
                                filled = 0
                                encoder.encode(gathered, frameSamples).forEach(::ship)
                            }
                        }
                    }
                } catch (e: Exception) {
                    // A lost datagram is fine; a dead link is noticed by the control loop.
                }
            }
        }

        private fun ship(payload: ByteArray) {
            val c = counter++
            val header = Wire.audioHeader(sid, c)
            val datagram = header + audioCipher.seal(sid, c, header, payload)
            if (outbox != null) {
                outbox.audio(Wire.audioFrame(datagram))
            } else {
                udp?.send(DatagramPacket(datagram, datagram.size))
            }
        }

        fun run(input: java.io.InputStream, open: Crypto.Sealer) {
            val reader = Thread({
                try {
                    while (!closed) {
                        val message = Wire.read(input, open)
                        lastHeard = System.currentTimeMillis()
                        when (message.optString("t")) {
                            "set" -> onSet(message)
                            "fx" -> PcFx.update(message)
                            "fx_presets" -> PcFx.savePresets(message)
                            "link" -> LinkInfoStatus.update(message)
                            "bye" -> {
                                fail("bye from the PC")
                                byeReceived = true
                                byeByUser = message.optString("why") == "user"
                                break
                            }
                        }
                    }
                } catch (e: Exception) {
                    // Closed or broken: the loop below ends.
                    fail("read: ${e.javaClass.simpleName} ${e.message.orEmpty()}")
                }
                close()
            }, "MaterialMic-link-reader")
            reader.start()
            try {
                var lastPing = 0L
                var lastTick = System.currentTimeMillis()
                while (!closed && !stopped) {
                    val now = System.currentTimeMillis()
                    // If this loop itself was frozen (the phone slept), the PC's silence says nothing:
                    // ping now and give it a fresh chance to answer before calling the link dead.
                    if (now - lastTick > STALL_MS) {
                        lastHeard = now
                        lastPing = 0L
                    }
                    lastTick = now
                    if (now - lastPing >= PING_MS) {
                        send(JSONObject().put("t", "ping"))
                        lastPing = now
                    }
                    if (now - lastHeard > DEAD_MS) {
                        fail("silent for ${(now - lastHeard) / 1000} s")
                        break
                    }
                    // Wakes up at once when the connection is closed (e.g. the PC said goodbye).
                    closeSignal.await(300, java.util.concurrent.TimeUnit.MILLISECONDS)
                }
                if (stopped) {
                    fail("stopped on the phone")
                    // (the goodbye itself is sent by stop())
                }
            } finally {
                close()
                reader.join(500)
            }
        }

        /** Tells the PC this ends on purpose (`why`: "user" or "restart"), then closes our sending side. */
        fun goodbye(why: String) {
            if (closed) {
                fail("stop($why): the connection was already closed")
                return
            }
            send(JSONObject().put("t", "bye").put("why", why))
            outbox?.drain(400)
            fail(if (closed) "stop($why): the goodbye could not be sent" else "stop($why): goodbye sent")
            try {
                pipe.endOutput()
                // Give the goodbye a moment to arrive before the connection is closed.
                Thread.sleep(if (outbox != null) 80 else 40)
            } catch (e: Exception) {
                // Already closed.
            }
        }

        /** Ends this connection so that the link picks the way again (not a goodbye for good). */
        fun switchOver() {
            goodbye("restart")
            close()
        }

        fun close() {
            if (closed) return
            closed = true
            closeSignal.countDown()
            outbox?.close()
            closeQuietly(pipe.socket)
            udp?.close()
            synchronized(audioLock) { encoder?.close() }
        }
    }

    private companion object {
        /** Why the last connection ended; told to the PC on the next one, to help find problems. */
        @Volatile var lastDrop: String = ""

        const val RETRY_MS = 2_000L
        const val QUICK_RETRY_MS = 250L
        const val HOLD_MS = 6_000L
        const val DISCOVERY_MS = 8_000L
        /** Shorter when Bluetooth is there to be tried next. */
        const val SHORT_DISCOVERY_MS = 4_000L
        /** Time limits for connecting and the handshake. */
        const val SETUP_MS = 10_000L
        const val BT_SETUP_MS = 15_000L
        const val USB_PAUSE_MIN_MS = 4_000L
        const val USB_PAUSE_MAX_MS = 30_000L
        val USB_PROBE_WAITS = longArrayOf(1_000L, 3_000L, 5_000L)
        const val ACTION_TETHER_CHANGED = "android.net.conn.TETHER_STATE_CHANGED"
        const val CONNECT_MS = 4_000
        const val REMEMBERED_CONNECT_MS = 1_500
        const val KNOCK_MS = 400
        const val KNOCK_EVERY_MS = 1_000L
        const val PING_MS = 3_000L
        const val DEAD_MS = 10_000L
        const val STALL_MS = 2_000L
        /** Samples (all channels) in one raw packet; under 1 KiB so it fits one network packet. */
        const val RAW_PACKET_SAMPLES = 480
    }
}
