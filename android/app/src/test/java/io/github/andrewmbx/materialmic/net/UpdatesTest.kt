package io.github.andrewmbx.materialmic.net

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class UpdatesTest {
    @Test
    fun versionsAreComparedByNumberNotByText() {
        assertTrue(Updates.isNewer("0.1.0", "0.0.58"))
        assertTrue(Updates.isNewer("0.0.100", "0.0.99"))
        assertTrue(Updates.isNewer("v1.0.0", "0.9.9"))
        assertFalse(Updates.isNewer("0.0.58", "0.0.58"))
        assertFalse(Updates.isNewer("0.0.57", "0.0.58"))
    }

    @Test
    fun aBuildSuffixAndAnEmptyTagAreIgnored() {
        assertFalse(Updates.isNewer("0.1.0", "0.1.0-debug"))
        assertTrue(Updates.isNewer("0.1.1", "0.1.0-debug"))
        assertFalse(Updates.isNewer("", "0.0.58"))
    }

    @Test
    fun aPreReleaseIsOlderThanTheReleaseOfTheSameNumber() {
        assertTrue(Updates.isNewer("0.1.0", "0.1.0-rc7"))
        assertTrue(Updates.isNewer("0.1.1", "0.1.0-rc7"))
        assertFalse(Updates.isNewer("0.1.0", "0.1.0"))
        assertFalse(Updates.isNewer("0.1.0", "0.2.0-rc1"))
    }

    @Test
    fun theChecksumOfTheAskedFileIsTaken() {
        val hex = "a".repeat(64)
        val sums = "${"b".repeat(64)}  MaterialMic-Setup.exe\n$hex  MaterialMic.apk\n"
        assertTrue(Updates.sumFor(sums, "MaterialMic.apk") == hex)
        assertTrue(Updates.sumFor(sums, "other.apk") == null)
        assertTrue(Updates.sumFor("short  MaterialMic.apk", "MaterialMic.apk") == null)
    }
}
