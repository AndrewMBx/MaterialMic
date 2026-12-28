package io.github.andrewmbx.materialmic.net

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayOutputStream

class TransportsTest {
    private fun ip(a: Int, b: Int, c: Int, d: Int) = byteArrayOf(a.toByte(), b.toByte(), c.toByte(), d.toByte())

    @Test
    fun usbInterfaceNames() {
        listOf("rndis0", "ncm0", "usb0").forEach { assertTrue(UsbTether.isUsbName(it)) }
        listOf("wlan0", "rmnet_usb0", "lo").forEach { assertFalse(UsbTether.isUsbName(it)) }
    }

    @Test
    fun aSlash24IsEveryOtherHost() {
        val hosts = UsbTether.hosts(ip(192, 168, 42, 129), 24)
        assertEquals(253, hosts.size)
        assertEquals("192.168.42.1", hosts.first())
        assertEquals("192.168.42.254", hosts.last())
        assertFalse("192.168.42.129" in hosts)
    }

    @Test
    fun theSearchIsNeverWiderThanASlash24() {
        assertEquals(253, UsbTether.hosts(ip(10, 1, 2, 3), 8).size)
        assertEquals(listOf("10.0.0.6"), UsbTether.hosts(ip(10, 0, 0, 5), 30))
        assertTrue(UsbTether.contains(ip(192, 168, 1, 10), 24, ip(192, 168, 1, 200)))
        assertFalse(UsbTether.contains(ip(192, 168, 1, 10), 24, ip(192, 168, 2, 10)))
    }

    @Test
    fun audioFramesCarryTheTopBit() {
        val frame = Wire.audioFrame(ByteArray(300) { it.toByte() })
        assertEquals(302, frame.size)
        assertEquals(0x81.toByte(), frame[0])
        assertEquals(0x2C.toByte(), frame[1])
        assertArrayEquals(ByteArray(300) { it.toByte() }, frame.copyOfRange(2, frame.size))
    }

    @Test
    fun controlFramesAreWrittenInOrder() {
        val out = ByteArrayOutputStream()
        val outbox = Outbox(out) { throw it }
        outbox.control(byteArrayOf(1))
        outbox.control(byteArrayOf(2))
        assertTrue(outbox.drain(2_000))
        assertArrayEquals(byteArrayOf(1, 2), out.toByteArray())
        outbox.close()
    }
}
