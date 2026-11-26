package io.github.andrewmbx.materialmic.audio

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class MicSettingsTest {
    @Test
    fun readyHasNoTimeLimitUnlessOneIsChosen() {
        val on = MicSettings().withReady(true, now = 1_000L)
        assertTrue(on.ready)
        assertEquals(0L, on.readyUntil)
        assertFalse(on.readyExpired(now = 10_000_000_000L))
    }

    @Test
    fun aChosenLimitTurnsReadyOffWhenItRunsOut() {
        val on = MicSettings(readyMinutes = 60).withReady(true, now = 0L)
        assertEquals(60 * 60_000L, on.readyUntil)
        assertFalse(on.readyExpired(now = 59 * 60_000L))
        assertTrue(on.readyExpired(now = 61 * 60_000L))
    }
}
