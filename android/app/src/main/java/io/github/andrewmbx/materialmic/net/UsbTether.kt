package io.github.andrewmbx.materialmic.net

import java.net.Inet4Address
import java.net.InetSocketAddress
import java.net.NetworkInterface
import java.net.Socket
import java.util.concurrent.Callable
import java.util.concurrent.Executors

/**
 * USB tethering (see docs/PROTOCOL.md): an IP network between the phone and the PC that is not an
 * Android `Network`, so it is found by its interface name and searched address by address. Plain
 * JVM, so it is unit-testable.
 */
object UsbTether {
    class Iface(val name: String, val address: Inet4Address, val prefix: Int)

    private const val SCAN_THREADS = 32
    private const val SCAN_TIMEOUT_MS = 300

    fun isUsbName(name: String): Boolean =
        name.startsWith("rndis") || name.startsWith("ncm") || name.startsWith("usb")

    /** Wi-Fi, the phone's own hotspot or a wired adapter: places the usual search can reach. */
    private fun isLanName(name: String): Boolean =
        name.startsWith("wlan") || name.startsWith("swlan") || name.startsWith("softap") ||
            name.startsWith("ap") || name.startsWith("eth")

    private fun up(match: (String) -> Boolean): List<Iface> = try {
        NetworkInterface.getNetworkInterfaces()?.toList().orEmpty()
            .filter { match(it.name) && it.isUp }
            .mapNotNull { net ->
                net.interfaceAddresses.firstNotNullOfOrNull { a ->
                    (a.address as? Inet4Address)?.let { Iface(net.name, it, a.networkPrefixLength.toInt()) }
                }
            }
    } catch (e: Exception) {
        emptyList()
    }

    /** The USB tether interfaces that are up now (usually none or one). */
    fun interfaces(): List<Iface> = up(::isUsbName).take(2)

    fun lanUp(): Boolean = up(::isLanName).isNotEmpty()

    /** The USB interface whose subnet holds [address], if any. */
    fun ifaceFor(address: InetSocketAddress, ifaces: List<Iface> = interfaces()): Iface? {
        val ip = address.address as? Inet4Address ?: return null
        return ifaces.firstOrNull { contains(it.address.address, it.prefix, ip.address) }
    }

    /** A socket for the tether: tied to its address and to no Android network. */
    fun socket(iface: Iface): Socket = Socket().also {
        try {
            it.bind(InetSocketAddress(iface.address, 0))
        } catch (e: Exception) {
            // The system picks the address.
        }
    }

    private fun toInt(ip: ByteArray): Int = ip.fold(0) { value, b -> (value shl 8) or (b.toInt() and 0xFF) }

    private fun dotted(ip: Int): String = "${ip ushr 24 and 0xFF}.${ip ushr 16 and 0xFF}.${ip ushr 8 and 0xFF}.${ip and 0xFF}"

    /** The netmask of a prefix, never wider than a /24: the search stays at 254 addresses at most. */
    private fun mask(prefix: Int): Int = -1 shl (32 - if (prefix in 25..32) prefix else 24)

    fun contains(local: ByteArray, prefix: Int, other: ByteArray): Boolean =
        toInt(local) and mask(prefix) == toInt(other) and mask(prefix)

    /** Every other host address of the subnet of [local]. */
    fun hosts(local: ByteArray, prefix: Int): List<String> {
        val mask = mask(prefix)
        val own = toInt(local)
        val network = own and mask
        val last = mask.inv() - 1
        return (1..last).map { network or it }.filter { it != own }.map(::dotted)
    }

    /** The addresses of the tether where something accepts a connection at [port]. */
    fun scan(port: Int, ifaces: List<Iface>): List<InetSocketAddress> {
        val tasks = ifaces.flatMap { iface ->
            hosts(iface.address.address, iface.prefix).map { host ->
                Callable {
                    try {
                        val address = InetSocketAddress(host, port)
                        socket(iface).use { it.connect(address, SCAN_TIMEOUT_MS) }
                        address
                    } catch (e: Exception) {
                        null
                    }
                }
            }
        }
        if (tasks.isEmpty()) return emptyList()
        val pool = Executors.newFixedThreadPool(minOf(SCAN_THREADS, tasks.size))
        return try {
            pool.invokeAll(tasks).mapNotNull { it.get() }
        } finally {
            pool.shutdownNow()
        }
    }
}
