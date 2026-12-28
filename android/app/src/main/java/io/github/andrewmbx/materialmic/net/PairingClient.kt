package io.github.andrewmbx.materialmic.net

import android.annotation.SuppressLint
import android.bluetooth.BluetoothDevice
import android.content.Context
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.util.Timer
import java.util.TimerTask
import org.json.JSONObject
import java.net.InetSocketAddress
import java.net.Socket
import java.security.MessageDigest

/** Why a pairing by code did not happen. */
enum class PairFail { UNREACHABLE, EXPIRED, REFUSED, NOT_THE_PC, OTHER }

class PairingException(val reason: PairFail, message: String? = null) : Exception(message ?: reason.name)

/**
 * Pairs this phone with a receiver. The person says yes on the PC (it shows this phone's name); the
 * phone only waits. A code shown on the PC's screen (scanned by the camera) is the other way in.
 */
object PairingClient {

    /** Pairs with the receiver at [host]:[port]. Returns the paired PC, or throws if anything fails. */
    fun pair(host: String, port: Int, store: PairingStore): PairedPc {
        val address = InetSocketAddress(host, port)
        val cable = UsbTether.ifaceFor(address)
        val socket = if (cable != null) UsbTether.socket(cable) else Lan.tcp()
        socket.use {
            it.tcpNoDelay = true
            it.connect(address, 4_000)
            it.soTimeout = 90_000
            val pc = request(store, it.getInputStream(), it.getOutputStream())
            store.rememberAddress(pc.id, address)
            return pc
        }
    }

    /** The same with a computer bonded over Bluetooth, by its Bluetooth address. */
    @SuppressLint("MissingPermission")
    fun pairNearbyBluetooth(context: Context, mac: String, store: PairingStore): PairedPc {
        val device = BtLink.candidates(context, mac).firstOrNull { it.address == mac }
            ?: throw PairingException(PairFail.UNREACHABLE)
        return try {
            overBluetooth(device) { input, output ->
                request(store, input, output).also { store.rememberBluetooth(it.id, mac) }
            }
        } catch (e: IOException) {
            throw PairingException(PairFail.UNREACHABLE)
        }
    }

    /** Asks to pair over an open stream; the PC's person answers. */
    private fun request(store: PairingStore, input: InputStream, output: OutputStream): PairedPc {
        val keys = Crypto.generateKeyPair()
        val nA = Crypto.randomBytes(16)
        Wire.write(
            output,
            JSONObject()
                .put("t", "pair1").put("v", 1)
                .put("id", store.phoneId).put("name", store.phoneName)
                .put("commit", Crypto.commitment(keys.publicRaw, nA).toB64()),
        )
        val pair2 = Wire.read(input)
        check(pair2.optString("t") == "pair2") { "unexpected reply" }
        val pkB = pair2.getString("pk").fromB64()
        val nB = pair2.getString("n").fromB64()
        Wire.write(
            output,
            JSONObject().put("t", "pair3").put("pk", keys.publicRaw.toB64()).put("n", nA.toB64()),
        )

        val z = Crypto.ecdh(keys.private, pkB)
        val secrets = Crypto.pairingSecrets(z, keys.publicRaw, pkB, nA, nB)
        val pcName = pair2.optString("name", "PC")
        val pcId = pair2.getString("id")

        // The PC answers when its person does. This phone has nothing to confirm.
        val pcAnswer = Wire.read(input)
        val accepted = pcAnswer.optString("t") == "pair_ok"
        Wire.write(output, JSONObject().put("t", if (accepted) "pair_ok" else "pair_no"))
        if (!accepted) throw PairingException(PairFail.REFUSED)

        val pc = PairedPc(pcId, pcName, secrets.key)
        store.add(pc)
        return pc
    }

    /**
     * Pairs by the code on the PC's screen. The phone proves it saw the code, the PC's person says
     * yes to this phone, and the PC proves it holds the key the code was made for.
     * The code works over a USB tether, Wi-Fi or (with [bluetooth] on) Bluetooth, tried in that order.
     * [onWaiting] is called once the PC is waiting for its person's answer.
     */
    fun pairQr(offer: QrOffer, store: PairingStore, context: Context, bluetooth: Boolean, onWaiting: () -> Unit = {}): PairedPc {
        openTcp(offer)?.let { (socket, address) ->
            socket.use {
                it.tcpNoDelay = true
                it.soTimeout = 90_000
                val pc = exchange(offer, store, it.getInputStream(), it.getOutputStream(), onWaiting)
                // Where it was reached: the USB search needs the port, with no Wi-Fi to learn it from.
                store.rememberAddress(pc.id, address)
                return pc
            }
        }
        var failure = PairingException(PairFail.UNREACHABLE)
        if (bluetooth) {
            for (device in BtLink.candidates(context, null)) {
                try {
                    return pairBluetooth(device, offer, store, onWaiting)
                } catch (e: PairingException) {
                    // Another computer has no such code: go on to the next one.
                    if (e.reason == PairFail.REFUSED) throw e
                    failure = e
                } catch (e: Exception) {
                    // Not reachable, or not running the program.
                }
            }
        }
        throw failure
    }

    /** A connection to one of the code's addresses, or to the PC's address on a USB tether. */
    private fun openTcp(offer: QrOffer): Pair<Socket, InetSocketAddress>? {
        val cables = UsbTether.interfaces()
        fun knock(address: InetSocketAddress): Pair<Socket, InetSocketAddress>? {
            val cable = UsbTether.ifaceFor(address, cables)
            val socket = if (cable != null) UsbTether.socket(cable) else Lan.tcp()
            return try {
                socket.connect(address, 1_500)
                socket to address
            } catch (e: Exception) {
                try {
                    socket.close()
                } catch (ignored: Exception) {
                    // Closed.
                }
                null
            }
        }
        for (host in offer.addrs) knock(InetSocketAddress(host, offer.port))?.let { return it }
        // The tether may have come up after the code was drawn.
        return UsbTether.scan(offer.port, cables).firstNotNullOfOrNull { knock(it) }
    }

    private fun pairBluetooth(device: BluetoothDevice, offer: QrOffer, store: PairingStore, onWaiting: () -> Unit): PairedPc =
        overBluetooth(device) { input, output ->
            exchange(offer, store, input, output, onWaiting).also { store.rememberBluetooth(it.id, device.address) }
        }

    @SuppressLint("MissingPermission")
    private fun <T> overBluetooth(device: BluetoothDevice, block: (InputStream, OutputStream) -> T): T {
        val socket = device.createRfcommSocketToServiceRecord(BtLink.SERVICE)
        // A Bluetooth socket has no read time limit: closing it is what ends a wait.
        val watchdog = Timer()
        watchdog.schedule(
            object : TimerTask() {
                override fun run() {
                    try {
                        socket.close()
                    } catch (e: Exception) {
                        // Closed.
                    }
                }
            },
            90_000L,
        )
        try {
            return socket.use {
                it.connect()
                block(it.inputStream, it.outputStream)
            }
        } finally {
            watchdog.cancel()
        }
    }

    private fun exchange(offer: QrOffer, store: PairingStore, input: InputStream, output: OutputStream, onWaiting: () -> Unit): PairedPc {
        val keys = Crypto.generateKeyPair()
        val nA = Crypto.randomBytes(16)
        Wire.write(
            output,
            JSONObject()
                .put("t", "pairq")
                .put("id", store.phoneId).put("name", store.phoneName)
                .put("pk", keys.publicRaw.toB64()).put("n", nA.toB64())
                .put("mac", Crypto.qrRequestMac(offer.token, keys.publicRaw, nA).toB64()),
        )
        val first = Wire.read(input)
        when (first.optString("t")) {
            "pairq_wait" -> onWaiting()
            "error" -> throw PairingException(
                if (first.optString("code").startsWith("qr_")) PairFail.EXPIRED else PairFail.OTHER,
                first.optString("code"),
            )
            else -> throw PairingException(PairFail.OTHER, "unexpected reply")
        }

        val second = Wire.read(input)
        when (second.optString("t")) {
            "pairq2" -> Unit
            "pair_no" -> throw PairingException(PairFail.REFUSED)
            else -> throw PairingException(PairFail.OTHER, "unexpected reply")
        }
        val pkB = second.getString("pk").fromB64()
        val nB = second.getString("n").fromB64()
        // The key must be the one in the code, or this is not the PC that showed it.
        if (!MessageDigest.isEqual(Crypto.fingerprint(pkB), offer.fingerprint)) {
            throw PairingException(PairFail.NOT_THE_PC)
        }
        val z = Crypto.ecdh(keys.private, pkB)
        val qr = Crypto.qrPairingKey(z, keys.publicRaw, pkB, nA, nB, offer.token)
        val expected = Crypto.qrReplyMac(qr.key, qr.transcript)
        if (!MessageDigest.isEqual(expected, second.optString("mac").fromB64())) {
            throw PairingException(PairFail.NOT_THE_PC)
        }
        Wire.write(output, JSONObject().put("t", "pair_ok"))

        val pc = PairedPc(second.getString("id"), second.optString("name", offer.name).ifBlank { "PC" }, qr.key)
        store.add(pc)
        return pc
    }
}
