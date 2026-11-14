package io.github.andrewmbx.materialmic.net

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
        Lan.tcp().use { socket ->
            socket.tcpNoDelay = true
            socket.connect(InetSocketAddress(host, port), 4_000)
            socket.soTimeout = 90_000
            val input = socket.getInputStream()
            val output = socket.getOutputStream()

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
    }

    /**
     * Pairs by the code on the PC's screen. The phone proves it saw the code, the PC's person says
     * yes to this phone, and the PC proves it holds the key the code was made for.
     * [onWaiting] is called once the PC is waiting for its person's answer.
     */
    fun pairQr(offer: QrOffer, store: PairingStore, onWaiting: () -> Unit = {}): PairedPc {
        var socket: Socket? = null
        for (host in offer.addrs) {
            val candidate = Lan.tcp()
            try {
                candidate.connect(InetSocketAddress(host, offer.port), 1_500)
                socket = candidate
                break
            } catch (e: Exception) {
                try {
                    candidate.close()
                } catch (ignored: Exception) {
                    // Closed.
                }
            }
        }
        val conn = socket ?: throw PairingException(PairFail.UNREACHABLE)
        conn.use {
            it.tcpNoDelay = true
            it.soTimeout = 90_000
            val input = it.getInputStream()
            val output = it.getOutputStream()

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
}
