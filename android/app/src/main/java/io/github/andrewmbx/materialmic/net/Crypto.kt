package io.github.andrewmbx.materialmic.net

import java.math.BigInteger
import java.security.AlgorithmParameters
import java.security.KeyFactory
import java.security.KeyPairGenerator
import java.security.MessageDigest
import java.security.PrivateKey
import java.security.PublicKey
import java.security.SecureRandom
import java.security.spec.ECGenParameterSpec
import java.security.spec.ECParameterSpec
import java.security.spec.ECPoint
import java.security.spec.ECPrivateKeySpec
import java.security.spec.ECPublicKeySpec
import javax.crypto.Cipher
import javax.crypto.KeyAgreement
import javax.crypto.Mac
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/** Key derivation and AES-256-GCM exactly as in docs/PROTOCOL.md. Plain JVM, so it is unit-testable. */
object Crypto {
    private val random = SecureRandom()

    fun randomBytes(size: Int): ByteArray = ByteArray(size).also { random.nextBytes(it) }

    fun sha256(data: ByteArray): ByteArray = MessageDigest.getInstance("SHA-256").digest(data)

    private fun hmac(key: ByteArray, data: ByteArray): ByteArray {
        val mac = Mac.getInstance("HmacSHA256")
        mac.init(SecretKeySpec(key, "HmacSHA256"))
        return mac.doFinal(data)
    }

    /** HKDF-SHA256: extract with [salt], expand with [info]. */
    fun hkdf(ikm: ByteArray, salt: ByteArray, info: ByteArray, length: Int): ByteArray {
        val prk = hmac(if (salt.isEmpty()) ByteArray(32) else salt, ikm)
        return expand(prk, info, length)
    }

    private fun expand(prk: ByteArray, info: ByteArray, length: Int): ByteArray {
        val out = ByteArray(length)
        var previous = ByteArray(0)
        var filled = 0
        var counter = 1
        while (filled < length) {
            previous = hmac(prk, previous + info + byteArrayOf(counter.toByte()))
            val take = minOf(previous.size, length - filled)
            previous.copyInto(out, filled, 0, take)
            filled += take
            counter++
        }
        return out
    }

    /**
     * The signature a PC adds to a wake-up call (see docs/PROTOCOL.md): HMAC-SHA256, with a key
     * made from the pairing key, over the phone's challenge, both ids and the port.
     */
    fun wakeMac(pairingKey: ByteArray, challenge: ByteArray, pcId: String, phoneId: String, port: Int): ByteArray {
        val key = hkdf(pairingKey, ByteArray(0), "mm1 wake".toByteArray(), 32)
        val data = challenge + pcId.toByteArray() + phoneId.toByteArray() +
            byteArrayOf((port ushr 8).toByte(), port.toByte())
        return hmac(key, data)
    }

    class SessionKeys(val phoneToPc: ByteArray, val pcToPhone: ByteArray, val audio: ByteArray)

    fun sessionKeys(pairingKey: ByteArray, nPhone: ByteArray, nPc: ByteArray): SessionKeys {
        val salt = nPhone + nPc
        fun key(info: String) = hkdf(pairingKey, salt, info.toByteArray(), 32)
        return SessionKeys(key("mm1 phone-to-pc"), key("mm1 pc-to-phone"), key("mm1 audio"))
    }

    class PairingSecrets(val key: ByteArray, val code: String)

    fun pairingSecrets(z: ByteArray, pkA: ByteArray, pkB: ByteArray, nA: ByteArray, nB: ByteArray): PairingSecrets {
        val transcript = pkA + pkB + nA + nB
        val key = hkdf(z, transcript, "mm1 pairing key".toByteArray(), 32)
        val sas = hkdf(z, transcript, "mm1 sas".toByteArray(), 4)
        val number = BigInteger(1, sas).mod(BigInteger.valueOf(1_000_000)).toInt()
        return PairingSecrets(key, "%06d".format(number))
    }

    fun commitment(pk: ByteArray, nonce: ByteArray): ByteArray = sha256(pk + nonce)

    // ---- Pairing by QR code (docs/PROTOCOL.md) ----

    /** The first 16 bytes of the key's SHA-256: what the code carries to say which key is the PC's. */
    fun fingerprint(pk: ByteArray): ByteArray = sha256(pk).copyOf(16)

    /** The phone's proof that it saw the code: a MAC under the secret that was in it. */
    fun qrRequestMac(token: ByteArray, pkA: ByteArray, nA: ByteArray): ByteArray =
        hmac(token, "mm1 qr1".toByteArray() + pkA + nA)

    class QrKey(val key: ByteArray, val transcript: ByteArray)

    fun qrPairingKey(z: ByteArray, pkA: ByteArray, pkB: ByteArray, nA: ByteArray, nB: ByteArray, token: ByteArray): QrKey {
        val transcript = pkA + pkB + nA + nB + token
        return QrKey(hkdf(z, transcript, "mm1 pairing key qr".toByteArray(), 32), transcript)
    }

    /** The PC's proof that it has the key the code was made for. */
    fun qrReplyMac(key: ByteArray, transcript: ByteArray): ByteArray = hmac(key, "mm1 qr2".toByteArray() + transcript)

    // ---- P-256 ----

    private val curve: ECParameterSpec by lazy {
        val params = AlgorithmParameters.getInstance("EC")
        params.init(ECGenParameterSpec("secp256r1"))
        params.getParameterSpec(ECParameterSpec::class.java)
    }

    class EcKeyPair(val private: PrivateKey, val publicRaw: ByteArray)

    fun generateKeyPair(): EcKeyPair {
        val generator = KeyPairGenerator.getInstance("EC")
        generator.initialize(ECGenParameterSpec("secp256r1"))
        val pair = generator.generateKeyPair()
        val point = (pair.public as java.security.interfaces.ECPublicKey).w
        return EcKeyPair(pair.private, encodePoint(point))
    }

    fun privateKeyFromScalar(scalar: ByteArray): PrivateKey =
        KeyFactory.getInstance("EC").generatePrivate(ECPrivateKeySpec(BigInteger(1, scalar), curve))

    /** `04 || X || Y`, 65 bytes. */
    fun encodePoint(point: ECPoint): ByteArray =
        byteArrayOf(4) + fixed32(point.affineX) + fixed32(point.affineY)

    private fun fixed32(value: BigInteger): ByteArray {
        val raw = value.toByteArray()
        val out = ByteArray(32)
        val copy = minOf(raw.size, 32)
        raw.copyInto(out, 32 - copy, raw.size - copy, raw.size)
        return out
    }

    fun decodePublic(raw: ByteArray): PublicKey {
        require(raw.size == 65 && raw[0].toInt() == 4) { "bad public key" }
        val x = BigInteger(1, raw.copyOfRange(1, 33))
        val y = BigInteger(1, raw.copyOfRange(33, 65))
        return KeyFactory.getInstance("EC").generatePublic(ECPublicKeySpec(ECPoint(x, y), curve))
    }

    /** The 32-byte X coordinate of the shared point. */
    fun ecdh(private: PrivateKey, peerRaw: ByteArray): ByteArray {
        val agreement = KeyAgreement.getInstance("ECDH")
        agreement.init(private)
        agreement.doPhase(decodePublic(peerRaw), true)
        return agreement.generateSecret()
    }

    // ---- AES-GCM ----

    private fun gcm(mode: Int, key: ByteArray, nonce: ByteArray, aad: ByteArray?, data: ByteArray): ByteArray {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(mode, SecretKeySpec(key, "AES"), GCMParameterSpec(128, nonce))
        if (aad != null) cipher.updateAAD(aad)
        return cipher.doFinal(data)
    }

    private fun counterNonce(prefix: ByteArray, counter: Long): ByteArray {
        val nonce = ByteArray(12)
        prefix.copyInto(nonce)
        for (i in 0 until 8) nonce[11 - i] = (counter ushr (8 * i)).toByte()
        return nonce
    }

    /** One direction of the control channel: a key and a counter. */
    class Sealer(private val key: ByteArray) {
        private var counter = 0L
        private val prefix = ByteArray(4)

        fun seal(plain: ByteArray): ByteArray =
            gcm(Cipher.ENCRYPT_MODE, key, counterNonce(prefix, counter++), null, plain)

        fun open(data: ByteArray): ByteArray {
            val plain = gcm(Cipher.DECRYPT_MODE, key, counterNonce(prefix, counter), null, data)
            counter++
            return plain
        }
    }

    /** Audio packets: the nonce is sid || counter, and the 14-byte header is authenticated. */
    class AudioCipher(private val key: ByteArray) {
        fun seal(sid: Int, counter: Long, header: ByteArray, plain: ByteArray): ByteArray {
            val prefix = ByteArray(4) { (sid ushr (24 - 8 * it)).toByte() }
            return gcm(Cipher.ENCRYPT_MODE, key, counterNonce(prefix, counter), header, plain)
        }
    }
}
