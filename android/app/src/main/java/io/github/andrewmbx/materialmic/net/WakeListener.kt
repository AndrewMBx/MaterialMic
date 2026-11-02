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

    @Synchronized
    fun start() {
        if (server != null) return
        val socket = ServerSocket(0)
        server = socket
        multicast = context.applicationContext.getSystemService(WifiManager::class.java)
            ?.createMulticastLock("MaterialMic:ready")
            ?.also {
                it.setReferenceCounted(false)
                it.acquire()
            }
        val info = NsdServiceInfo().apply {
            serviceName = store.phoneId
            serviceType = SERVICE_TYPE
            port = socket.localPort
            setAttribute("v", "1")
            setAttribute("id", store.phoneId)
            setAttribute("name", store.phoneName)
        }
        val listener = object : NsdManager.RegistrationListener {
            override fun onServiceRegistered(info: NsdServiceInfo) = Unit
            override fun onRegistrationFailed(info: NsdServiceInfo, errorCode: Int) = Unit
            override fun onServiceUnregistered(info: NsdServiceInfo) = Unit
            override fun onUnregistrationFailed(info: NsdServiceInfo, errorCode: Int) = Unit
        }
        registration = listener
        try {
            nsd.registerService(info, NsdManager.PROTOCOL_DNS_SD, listener)
        } catch (e: IllegalArgumentException) {
            registration = null
        }
        thread = Thread({ acceptLoop(socket) }, "MaterialMic-ready").also { it.start() }
    }

    @Synchronized
    fun stop() {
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
        if (request.optString("t") != "wake") return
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

    companion object {
        const val SERVICE_TYPE = "_materialmic-phone._tcp."
    }
}
