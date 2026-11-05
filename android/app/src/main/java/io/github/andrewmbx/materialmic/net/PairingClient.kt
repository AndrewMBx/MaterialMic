package io.github.andrewmbx.materialmic.net

import org.json.JSONObject
import java.net.InetSocketAddress
import java.net.Socket

/** Pairs this phone with a receiver. The person must confirm the same 6-digit code on both. */
object PairingClient {

    /**
     * [confirm] gets the PC name and the code and returns true if the person says it matches.
     * Returns the paired PC, or throws if anything fails or either side refuses.
     */
    fun pair(
        host: String,
        port: Int,
        store: PairingStore,
        confirm: (pcName: String, code: String) -> Boolean,
    ): PairedPc {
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

            val accepted = confirm(pcName, secrets.code)
            val pcAnswer = Wire.read(input)
            Wire.write(output, JSONObject().put("t", if (accepted) "pair_ok" else "pair_no"))
            check(accepted && pcAnswer.optString("t") == "pair_ok") { "pairing was not confirmed" }

            val pc = PairedPc(pcId, pcName, secrets.key)
            store.add(pc)
            return pc
        }
    }
}
