package io.github.andrewmbx.materialmic.audio

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PcFxStateTest {
    @Test
    fun voicesAreRecognised() {
        for (i in 0..3) assertEquals(i, PcFxState().withVoice(i).voice)
        assertEquals(-1, PcFxState().voice)
    }

    @Test
    fun theSimpleSlidersOnlyShowTheFiveStandardBands() {
        assertEquals(List(5) { 0f }, PcFxState().eq)
        assertNull(PcFxState(bands = EQ_READY[1]).eq)
    }

    @Test
    fun theCompressorAmountAndItsDetailsAgree() {
        assertEquals(0.4f, CompSet().withAmount(0.4f).amount, 0.001f)
        assertEquals(0.4f, CompSet().amount, 0.001f)
    }

    @Test
    fun theCurveFollowsTheBands() {
        assertEquals(0f, responseDb(standardBands(), 1000f), 0.01f)
        assertEquals(6f, responseDb(listOf(EqBand(BandKind.Bell, 1000f, 6f)), 1000f), 0.1f)
    }
}
