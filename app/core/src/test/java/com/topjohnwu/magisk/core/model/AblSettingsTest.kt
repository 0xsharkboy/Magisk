package com.topjohnwu.magisk.core.model

import org.junit.Assert.assertEquals
import org.junit.Test

class AblSettingsTest {
    @Test
    fun keepsValidPair() = assertEquals(2 to 3, normalizeTiers(2, 3))

    @Test
    fun bumpsTier2() = assertEquals(4 to 5, normalizeTiers(4, 4))

    @Test
    fun clampsRange() = assertEquals(1 to 10, normalizeTiers(0, 20))

    @Test
    fun tier1AtMaxLeavesRoomForTier2() = assertEquals(9 to 10, normalizeTiers(10, 10))
}
