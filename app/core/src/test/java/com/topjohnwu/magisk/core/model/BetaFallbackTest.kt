package com.topjohnwu.magisk.core.model

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class BetaFallbackTest {
    @Test
    fun noStableReleaseDoesNotSwitchToBeta() = assertFalse(shouldFallBackToBeta(-1, 31000))

    @Test
    fun olderStableSwitchesToBeta() = assertTrue(shouldFallBackToBeta(31000, 31101))

    @Test
    fun sameStableDoesNotSwitch() = assertFalse(shouldFallBackToBeta(31101, 31101))

    @Test
    fun newerStableDoesNotSwitch() = assertFalse(shouldFallBackToBeta(31102, 31101))
}
