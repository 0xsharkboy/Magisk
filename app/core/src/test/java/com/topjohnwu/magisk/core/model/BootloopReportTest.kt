package com.topjohnwu.magisk.core.model

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class BootloopReportTest {
    private val full = """
        tier=1
        boot_count=2
        reason=bootloop
        culprit=lambda_test_bootloop_pfs
        disabled=lambda_test_benign,lambda_test_bootloop_pfs
        suspects=lambda_test_benign,lambda_test_bootloop_pfs
        healthy_list=present
        zygisk_disabled=0
    """.trimIndent()

    @Test
    fun parsesFullSummary() {
        val r = parseSummary("20261207-213000", full)
        assertEquals(
            BootloopReport(
                name = "20261207-213000",
                tier = 1,
                bootCount = 2,
                reason = "bootloop",
                culprit = "lambda_test_bootloop_pfs",
                disabled = listOf("lambda_test_benign", "lambda_test_bootloop_pfs"),
                suspects = listOf("lambda_test_benign", "lambda_test_bootloop_pfs"),
                healthyListPresent = true,
                zygiskDisabled = false,
            ),
            r
        )
    }

    @Test
    fun emptyListsAreEmpty() {
        val r = parseSummary("n", full.replace("disabled=lambda_test_benign,lambda_test_bootloop_pfs", "disabled="))
        assertEquals(emptyList<String>(), r?.disabled)
    }

    @Test
    fun missingKeysGiveNull() = assertNull(parseSummary("n", full.lines().drop(1).joinToString("\n")))
}

class GuidedReenableTest {
    @Test
    fun culpritsFromAnyReportComeLast() = assertEquals(
        listOf("b", "d", "a", "c"),
        guidedOrder(listOf("a", "b", "c", "d"), setOf("a", "c", "unknown", "mount"))
    )

    @Test
    fun noCulpritKeepsOrder() = assertEquals(listOf("x", "y"), guidedOrder(listOf("x", "y"), emptySet<String>()))

    @Test
    fun displayTimeFromSequencedName() =
        assertEquals("2026-12-07 21:30:00", reportDisplayTime("000003-20261207-213000"))

    @Test
    fun displayTimeFallsBackToName() = assertEquals("weird", reportDisplayTime("weird"))
}
