package com.topjohnwu.magisk.core.model

const val ABL_TIER_MIN = 1
const val ABL_TIER_MAX = 10

/**
 * Keep anti-bootloop thresholds in range, with tier 2 strictly after tier 1.
 */
fun normalizeTiers(tier1: Int, tier2: Int): Pair<Int, Int> {
    val t1 = tier1.coerceIn(ABL_TIER_MIN, ABL_TIER_MAX - 1)
    val t2 = tier2.coerceIn(t1 + 1, ABL_TIER_MAX)
    return t1 to t2
}

const val ABL_REPORTS_MIN = 1
const val ABL_REPORTS_MAX = 20
