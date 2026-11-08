package io.github.andrewmbx.materialmic.net

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.Handler
import android.os.Looper
import java.net.DatagramSocket
import java.net.Socket

/**
 * Keeps the Wi-Fi network requested while a link is wanted, and makes the app's sockets use it.
 *
 * Without this the sockets follow whatever network Android considers the default. When that
 * changes (Wi-Fi judged poor, mobile data taking over, a screen turning off) Android destroys the
 * sockets of the old one, which reads as "Software caused connection abort"; and a connection
 * attempt can leave through the mobile network and never reach the PC. A request for the Wi-Fi
 * network also tells Android that the app needs it, so it is not dropped for being "unused".
 */
object Lan {
    private var users = 0
    private var wifiCallback: ConnectivityManager.NetworkCallback? = null
    private var defaultCallback: ConnectivityManager.NetworkCallback? = null
    @Volatile private var wifi: Network? = null

    private class Note(val at: Long, val text: String)
    private val notes = ArrayDeque<Note>()

    @Synchronized
    private fun note(text: String) {
        notes.addLast(Note(System.currentTimeMillis(), text))
        while (notes.size > 6) notes.removeFirst()
    }

    /** The last few things that happened to the network, for the connection log. */
    @Synchronized
    fun recent(): String {
        val now = System.currentTimeMillis()
        return notes.takeLast(4).joinToString(", ") { "${it.text} ${(now - it.at) / 1000}s ago" }
    }

    @Synchronized
    fun acquire(context: Context) {
        users++
        if (wifiCallback != null) return
        val cm = context.applicationContext.getSystemService(ConnectivityManager::class.java) ?: return
        try {
            val request = NetworkRequest.Builder().addTransportType(NetworkCapabilities.TRANSPORT_WIFI).build()
            val callback = object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) {
                    wifi = network
                    note("wifi up")
                }

                override fun onLost(network: Network) {
                    if (wifi == network) wifi = null
                    note("wifi lost")
                }

                override fun onUnavailable() {
                    note("wifi unavailable")
                }
            }
            cm.requestNetwork(request, callback)
            wifiCallback = callback
        } catch (e: Exception) {
            // Not allowed here: sockets then use the default network, as before.
        }
        try {
            val callback = object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) {
                    val caps = cm.getNetworkCapabilities(network)
                    val kind = when {
                        caps == null -> "?"
                        caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> "wifi"
                        caps.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> "cell"
                        else -> "other"
                    }
                    note("default=$kind")
                }

                override fun onLost(network: Network) {
                    note("default lost")
                }
            }
            cm.registerDefaultNetworkCallback(callback)
            defaultCallback = callback
        } catch (e: Exception) {
            // Only for the log.
        }
    }

    /** Lets go of the request, a few seconds late: a link restarting right away keeps using it. */
    fun release(context: Context) {
        synchronized(this) {
            if (users > 0) users--
        }
        Handler(Looper.getMainLooper()).postDelayed({ closeIfUnused(context) }, 3_000)
    }

    /** Waits a moment for the Wi-Fi network to be reported after it was requested. */
    fun waitReady(millis: Long) {
        val end = System.currentTimeMillis() + millis
        while (wifi == null && wifiCallback != null && System.currentTimeMillis() < end) {
            try {
                Thread.sleep(50)
            } catch (e: InterruptedException) {
                Thread.currentThread().interrupt()
                return
            }
        }
    }

    @Synchronized
    private fun closeIfUnused(context: Context) {
        if (users > 0) return
        val cm = context.applicationContext.getSystemService(ConnectivityManager::class.java)
        for (callback in listOfNotNull(wifiCallback, defaultCallback)) {
            try {
                cm?.unregisterNetworkCallback(callback)
            } catch (e: Exception) {
                // Already gone.
            }
        }
        wifiCallback = null
        defaultCallback = null
        wifi = null
    }

    /** This phone's IPv4 address on the Wi-Fi network, if it has one. */
    fun localAddress(context: Context): java.net.InetAddress? = try {
        val cm = context.applicationContext.getSystemService(ConnectivityManager::class.java)
        val network = wifi ?: cm?.activeNetwork
        cm?.getLinkProperties(network)?.linkAddresses?.map { it.address }?.firstOrNull { it is java.net.Inet4Address }
    } catch (e: Exception) {
        null
    }

    /** A new TCP socket that goes out over Wi-Fi (or over the default network if there is none). */
    fun tcp(): Socket = try {
        wifi?.socketFactory?.createSocket() ?: Socket()
    } catch (e: Exception) {
        Socket()
    }

    /** Makes a UDP socket use the Wi-Fi network; call before `connect`. */
    fun bind(udp: DatagramSocket) {
        try {
            wifi?.bindSocket(udp)
        } catch (e: Exception) {
            // Stays on the default network.
        }
    }
}
