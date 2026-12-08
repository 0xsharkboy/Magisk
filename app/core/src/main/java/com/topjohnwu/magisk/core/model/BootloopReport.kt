package com.topjohnwu.magisk.core.model

/**
 * A Magisk Lambda bootloop report, parsed from
 * `/data/adb/lambda/reports/<name>/summary.prop` written by the daemon.
 */
data class BootloopReport(
    val name: String,
    val tier: Int,
    val bootCount: Int,
    val reason: String,
    val culprit: String,
    val disabled: List<String>,
    val suspects: List<String>,
    val healthyListPresent: Boolean,
    val zygiskDisabled: Boolean,
) {
    val culpritIsModule get() = culprit != CULPRIT_MOUNT && culprit != CULPRIT_UNKNOWN

    companion object {
        const val CULPRIT_MOUNT = "mount"
        const val CULPRIT_UNKNOWN = "unknown"
    }
}

private fun String.toIdList() = split(',').map { it.trim() }.filter { it.isNotEmpty() }

/** Parse a report summary; returns null if a required key is missing or invalid. */
fun parseSummary(name: String, content: String): BootloopReport? {
    val props = content.lines()
        .mapNotNull { line ->
            val idx = line.indexOf('=')
            if (idx <= 0) null else line.substring(0, idx).trim() to line.substring(idx + 1).trim()
        }
        .toMap()
    return BootloopReport(
        name = name,
        tier = props["tier"]?.toIntOrNull() ?: return null,
        bootCount = props["boot_count"]?.toIntOrNull() ?: return null,
        reason = props["reason"] ?: return null,
        culprit = props["culprit"] ?: return null,
        disabled = props["disabled"]?.toIdList() ?: return null,
        suspects = props["suspects"]?.toIdList() ?: return null,
        healthyListPresent = (props["healthy_list"] ?: return null) == "present",
        zygiskDisabled = (props["zygisk_disabled"] ?: return null) == "1",
    )
}

/**
 * Order in which to re-enable the modules still disabled by the protection ([protected], from
 * the markers on disk): modules named as the likely cause in any report go last.
 */
fun guidedOrder(protected: List<String>, culprits: Set<String>): List<String> =
    protected.filter { it !in culprits } + protected.filter { it in culprits }

/** `SSSSSS-YYYYmmdd-HHMMSS` -> `YYYY-mm-dd HH:MM:SS`; any other name is returned as is. */
fun reportDisplayTime(name: String): String {
    val parts = name.split('-')
    if (parts.size != 3 || parts[1].length != 8 || parts[2].length != 6) return name
    val (d, t) = parts[1] to parts[2]
    return "${d.substring(0, 4)}-${d.substring(4, 6)}-${d.substring(6, 8)} " +
        "${t.substring(0, 2)}:${t.substring(2, 4)}:${t.substring(4, 6)}"
}
