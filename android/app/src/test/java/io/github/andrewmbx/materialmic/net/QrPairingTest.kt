package io.github.andrewmbx.materialmic.net

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * Checks pairing by QR code against values produced by the Rust receiver (`qrpair.rs`): the same
 * inputs must give the same key, proofs and link, or the two sides would never pair.
 */
class QrPairingTest {
    private fun bytes(from: Int, count: Int) = ByteArray(count) { (from + it).toByte() }

    private val z = bytes(0, 32)
    private val pkA = bytes(100, 65)
    private val pkB = bytes(30, 65)
    private val nA = bytes(1, 16)
    private val nB = bytes(50, 16)
    private val token = bytes(200, 16)

    @Test
    fun keyAndProofsMatchRust() {
        val qr = Crypto.qrPairingKey(z, pkA, pkB, nA, nB, token)
        assertEquals("6cce4df7847cc4de15689fe6b24bc0fd9200c1f7189e2c1bcbe1f7110dbc9db1", qr.key.toHex())
        assertEquals("34943e930a7dc4c94b30d699af3b176b365a78499d13e7be1c04437f05ddcafa", Crypto.qrRequestMac(token, pkA, nA).toHex())
        assertEquals("2ebf90b78c4edc1e003ea534f76e6449fdb98703fae31485e24bd3d2fb3116e2", Crypto.qrReplyMac(qr.key, qr.transcript).toHex())
        assertEquals("f68d51ecd693f6163ec7e61ee1aaf8a3", Crypto.fingerprint(pkB).toHex())
    }

    @Test
    fun theLinkFromRustIsRead() {
        val link = "https://materialmic.pages.dev/p#AQMKERgfJi00O0JJUFdeZWzIIgLAqAAMCgAAB_aNUezWk_YWPsfmHuGq-KPIycrLzM3Oz9DR0tPU1dbXTWV1IFBDIMOj"
        val offer = QrOffer.parse(link)!!
        assertEquals("030a11181f262d343b424950575e656c", offer.pcId)
        assertEquals(51234, offer.port)
        assertEquals(listOf("192.168.0.12", "10.0.0.7"), offer.addrs)
        assertEquals("f68d51ecd693f6163ec7e61ee1aaf8a3", offer.fingerprint.toHex())
        assertArrayEquals(bytes(200, 16), offer.token)
        assertEquals("Meu PC ã", offer.name)
        // The app-only form carries the same bytes.
        val app = QrOffer.parse(link.replace("https://materialmic.pages.dev/p#", "materialmic://p/"))
        assertEquals(offer.pcId, app?.pcId)
    }

    @Test
    fun otherThingsAreNotCodes() {
        assertNull(QrOffer.parse(null))
        assertNull(QrOffer.parse("https://example.com/p#AQ"))
        assertNull(QrOffer.parse("https://materialmic.pages.dev/p#"))
        assertNull(QrOffer.parse("https://materialmic.pages.dev/p#!!"))
        assertNull(QrOffer.parse("materialmic://p/AAAA"))
    }
}
