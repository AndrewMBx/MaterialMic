package io.github.andrewmbx.materialmic.net

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.net.wifi.WifiManager
import org.json.JSONObject
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.SocketTimeoutException
import java.security.MessageDigest

/**
 * Lets a paired PC ask this phone to connect. The phone announces itself on the network
 * (`_materialmic-phone._tcp`) and answers a small, signed request (see docs/PROTOCOL.md).
 * It does nothing else, so staying "ready" costs almost no battery.
 *
 * While the person is on the "add a PC" screen it also says so (`pair=1`), so a PC can list this
 * phone and invite it to pair (see [setPairing] and docs/PROTOCOL.md).
 */
@Suppress("DEPRECATION")
class WakeListener(
    private val context: Context,
    private val store: PairingStore,
    /** A paired PC asked for a connection; this is the address to call back. */
    private val onWake: (PairedPc, InetSocketAddress) -> Unit,
) {
    private val nsd = context.applicationContext.getSystemService(NsdManager::class.java)
    private var server: ServerSocket? = null
    private var thread: Thread? = null
    private var registration: NsdManager.RegistrationListener? = null
    private var multicast: WifiManager.MulticastLock? = null

    /** The announcement is being replaced (its text changed): register again once the old one is gone. */
    private var replacing = false

    @Synchronized
    fun start() {
        if (server != null) return
        // The port of the first time again, if it is free: a PC that remembers it can call at once.
        val wanted = store.wakePort().takeIf { it in 1024..65535 } ?: 0
        val socket = try {
            ServerSocket(wanted)
        } catch (e: Exception) {
            ServerSocket(0)
        }
        store.rememberWakePort(socket.localPort)
        server = socket
        multicast = context.applicationContext.getSystemService(WifiManager::class.java)
            ?.createMulticastLock("MaterialMic:ready")
            ?.also {
                it.setReferenceCounted(false)
                it.acquire()
            }
        register(socket.localPort)
        synchronized(instances) { instances += this }
        thread = Thread({ acceptLoop(socket) }, "MaterialMic-ready").also { it.start() }
    }

    private fun register(port: Int) {
        val info = NsdServiceInfo().apply {
            serviceName = store.phoneId
            serviceType = SERVICE_TYPE
            this.port = port
            setAttribute("v", "1")
            setAttribute("id", store.phoneId)
            setAttribute("name", store.phoneName)
            if (pairing) setAttribute("pair", "1")
        }
        val listener = object : NsdManager.RegistrationListener {
            override fun onServiceRegistered(info: NsdServiceInfo) = Unit
            override fun onRegistrationFailed(info: NsdServiceInfo, errorCode: Int) = Unit
            override fun onServiceUnregistered(info: NsdServiceInfo) {
                synchronized(this@WakeListener) {
                    val again = server?.localPort
                    if (replacing && again != null) {
                        replacing = false
                        register(again)
                    }
                }
            }
            override fun onUnregistrationFailed(info: NsdServiceInfo, errorCode: Int) = Unit
        }
        registration = listener
        try {
            nsd.registerService(info, NsdManager.PROTOCOL_DNS_SD, listener)
        } catch (e: IllegalArgumentException) {
            registration = null
        }
    }

    /** The announcement says something different now (the pairing flag changed): say it again. */
    @Synchronized
    private fun announceAgain() {
        val old = registration ?: return
        val port = server?.localPort ?: return
        replacing = true
        registration = null
        try {
            nsd.unregisterService(old)
        } catch (e: IllegalArgumentException) {
            replacing = false
            register(port)
        }
    }

    @Synchronized
    fun stop() {
        synchronized(instances) { instances -= this }
        replacing = false
        registration?.let {
            try {
                nsd.unregisterService(it)
            } catch (e: IllegalArgumentException) {
                // Not registered.
            }
        }
        registration = null
        try {
            server?.close()
        } catch (e: Exception) {
            // Already closed.
        }
        server = null
        thread = null
        multicast?.let { if (it.isHeld) it.release() }
        multicast = null
    }

    private fun acceptLoop(socket: ServerSocket) {
        while (!socket.isClosed) {
            val client = try {
                socket.accept()
            } catch (e: Exception) {
                break
            }
            try {
                handle(client)
            } catch (e: Exception) {
                // A bad or slow caller: ignore it.
            } finally {
                try {
                    client.close()
                } catch (e: Exception) {
                    // Closed.
                }
            }
        }
    }

    private fun handle(client: Socket) {
        client.soTimeout = 4_000
        val output = client.getOutputStream()
        val challenge = Crypto.randomBytes(16)
        Wire.write(output, JSONObject().put("t", "challenge").put("n", challenge.toB64()))
        val request = try {
            Wire.read(client.getInputStream())
        } catch (e: SocketTimeoutException) {
            return
        }
        when (request.optString("t")) {
            "invite" -> {
                handleInvite(client, output, request)
                return
            }
            "wake" -> Unit
            else -> return
        }
        val pcId = request.optString("pc")
        val port = request.optInt("port", -1)
        val pc = store.pcs().firstOrNull { it.id == pcId }
        val expected = pc?.let { Crypto.wakeMac(it.key, challenge, pcId, store.phoneId, port) }
        val given = try {
            request.optString("mac").fromB64()
        } catch (e: Exception) {
            ByteArray(0)
        }
        if (pc == null || expected == null || port !in 1..65535 || !MessageDigest.isEqual(expected, given)) {
            Wire.write(output, JSONObject().put("t", "error").put("code", "denied"))
            return
        }
        Wire.write(output, JSONObject().put("t", "ok"))
        val host = (client.remoteSocketAddress as? InetSocketAddress)?.address ?: return
        onWake(pc, InetSocketAddress(host, port))
    }

    /**
     * A PC the person picked on the PC asks this phone to pair. Only answered while the app is open; the person says yes or no (see [inviteHandler]), then the phone calls the PC.
     */
    private fun handleInvite(client: Socket, output: java.io.OutputStream, request: JSONObject) {
        val handler = inviteHandler
        val pcId = request.optString("pc")
        val port = request.optInt("port", -1)
        val host = (client.remoteSocketAddress as? InetSocketAddress)?.address?.hostAddress
        if (!pairing || handler == null || pcId.isBlank() || port !in 1..65535 || host == null) {
            Wire.write(output, JSONObject().put("t", "error").put("code", "denied"))
            return
        }
        // The person has a minute to answer.
        client.soTimeout = 80_000
        val invite = PcInvite(pcId, request.optString("name").ifBlank { "PC" }.take(40), host, port)
        val allowed = try {
            handler(invite)
        } catch (e: Exception) {
            false
        }
        val answer = JSONObject().put("t", if (allowed) "ok" else "error")
        if (!allowed) answer.put("code", "declined")
        Wire.write(output, answer)
    }

    /** A PC that invited this phone to pair: its id and name, and where to call it. */
    data class PcInvite(val id: String, val name: String, val host: String, val port: Int)

    companion object {
        const val SERVICE_TYPE = "_materialmic-phone._tcp."

        private val instances = mutableSetOf<WakeListener>()

        /**
         * The port a PC can use to wake this phone, if a listener is running on it (0: none). It is
         * told to the PC when connecting, so the PC does not have to search for the phone next time.
         */
        fun wakePortInUse(store: PairingStore): Int {
            val wanted = store.wakePort()
            if (wanted == 0) return 0
            return synchronized(instances) { if (instances.any { it.server?.localPort == wanted }) wanted else 0 }
        }

        /** The "add a PC" screen is open: announce it, and answer invitations. */
        @Volatile
        private var pairing = false

        /**
         * Called on the listener's own thread with an invitation; returns true if the person said
         * yes (it may block until they do). Set by the screen that asks.
         */
        @Volatile
        var inviteHandler: ((PcInvite) -> Boolean)? = null

        /** Turns the "open to pairing" announcement on or off, for every listener that runs. */
        fun setPairing(on: Boolean) {
            if (pairing == on) return
            pairing = on
            val running = synchronized(instances) { instances.toList() }
            running.forEach { it.announceAgain() }
        }
    }
}
