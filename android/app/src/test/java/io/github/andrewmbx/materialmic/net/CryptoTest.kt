package io.github.andrewmbx.materialmic.net

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * Checks the phone's crypto against values produced by the Rust receiver
 * (`cargo test vectors -- --nocapture`). If these pass, both sides speak the same protocol.
 */
class CryptoTest {
    private val pkA = "040217e617f0b6443928278f96999e69a23a4f2c152bdf6d6cdf66e5b80282d4ed194a7debcb97712d2dda3ca85aa8765a56f45fc758599652f2897c65306e5794".fromHex()
    private val pkB = "04d65a93977caa3d1b081852ff57a79e465f1660577304baead505dd3a48589cf350185e895372df6221ea3a137557e473fddb6755f05bd507c3c533fce9c91285".fromHex()
    private val z = "ccfc261f58193c98ca4ad4a53bbac6f0ee29bc4d48438090446908622ca79af6".fromHex()
    private val nA = ByteArray(16) { 0xA1.toByte() }
    private val nB = ByteArray(16) { 0xB2.toByte() }

    @Test
    fun ecdhMatchesRust() {
        val a = Crypto.privateKeyFromScalar(ByteArray(32) { 0x11 })
        val b = Crypto.privateKeyFromScalar(ByteArray(32) { 0x22 })
        assertArrayEquals(z, Crypto.ecdh(a, pkB))
        assertArrayEquals(z, Crypto.ecdh(b, pkA))
    }

    @Test
    fun generatedKeysEncodeAs65Bytes() {
        val pair = Crypto.generateKeyPair()
        assertEquals(65, pair.publicRaw.size)
        assertEquals(4, pair.publicRaw[0].toInt())
        val other = Crypto.generateKeyPair()
        assertArrayEquals(
            Crypto.ecdh(pair.private, other.publicRaw),
            Crypto.ecdh(other.private, pair.publicRaw),
        )
    }

    @Test
    fun commitmentMatchesRust() {
        assertEquals(
            "2da0602a786c9ca40ec0c56b7673d81b2641b3e9e5a14f0cab6cbe4d9e9550f7",
            Crypto.commitment(pkA, nA).toHex(),
        )
    }

    @Test
    fun pairingSecretsMatchRust() {
        val secrets = Crypto.pairingSecrets(z, pkA, pkB, nA, nB)
        assertEquals("06194abc586ab91c9b47c51a30c7fbdbfcabaac719ec60e27c03dd02bd3925be", secrets.key.toHex())
        assertEquals("821438", secrets.code)
    }

    @Test
    fun sessionKeysMatchRust() {
        val key = "06194abc586ab91c9b47c51a30c7fbdbfcabaac719ec60e27c03dd02bd3925be".fromHex()
        val keys = Crypto.sessionKeys(key, nA, nB)
        assertEquals("84b8f8767adf3dce44e301a98f55238daa3f28bbbb0be551e27d63cc7b0efd2c", keys.phoneToPc.toHex())
        assertEquals("591ee687144cbb2309eb2ff2a5864967efe6b7ce7938a1f999719e6e30c1a754", keys.pcToPhone.toHex())
        assertEquals("f3ec05b90d1a7c28b441ca0c21bc01779e8ad0382a806fa44a8f2b5a2e289c3c", keys.audio.toHex())
    }

    @Test
    fun controlFramesMatchRust() {
        val key = "84b8f8767adf3dce44e301a98f55238daa3f28bbbb0be551e27d63cc7b0efd2c".fromHex()
        val sealer = Crypto.Sealer(key)
        val plain = "{\"t\":\"ping\"}".toByteArray()
        assertEquals("5ba117c9f96aa8526767632aad030dbf3ddce91b6a4e99a3509f28b0", sealer.seal(plain).toHex())
        assertEquals("6de24ff69178444a97d83a33cfcc8063378bfb1978e765bf0b7556b5", sealer.seal(plain).toHex())

        val opener = Crypto.Sealer(key)
        assertArrayEquals(plain, opener.open("5ba117c9f96aa8526767632aad030dbf3ddce91b6a4e99a3509f28b0".fromHex()))
    }

    @Test
    fun audioPacketMatchesRust() {
        val key = "f3ec05b90d1a7c28b441ca0c21bc01779e8ad0382a806fa44a8f2b5a2e289c3c".fromHex()
        val header = Wire.audioHeader(0x01020304, 7)
        assertEquals("01000102030400000000000000" + "07", header.toHex())
        val body = Crypto.AudioCipher(key).seal(0x01020304, 7, header, "opus-bytes".toByteArray())
        assertEquals("5949d449d1ae99254372fc36d98b8d7d22bb8237a5cf6d695525", body.toHex())
    }
}
