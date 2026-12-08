package com.topjohnwu.magisk.core.repository

import com.topjohnwu.magisk.core.model.BootloopReport
import com.topjohnwu.magisk.core.model.parseSummary
import com.topjohnwu.superuser.Shell
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Access to the Magisk Lambda bootloop reports written by the daemon (root required). */
object BootloopRepository {
    private const val REPORTS_DIR = "/data/adb/lambda/reports"
    private const val MODULE_ROOT = "/data/adb/modules"
    private const val PROTECTION_MARKER = "lambda_protection"
    private val SAFE_NAME = Regex("^[A-Za-z0-9._-]+$")

    private fun String.isSafe() = SAFE_NAME.matches(this)

    private fun exec(cmd: String): List<String> =
        Shell.cmd(cmd).exec().let { if (it.isSuccess) it.out else emptyList() }

    /** All reports, newest first. */
    suspend fun reports(): List<BootloopReport> = withContext(Dispatchers.IO) {
        exec("ls $REPORTS_DIR 2>/dev/null")
            .filter { it.isSafe() }
            .sortedDescending()
            .mapNotNull { name ->
                parseSummary(name, exec("cat $REPORTS_DIR/$name/summary.prop").joinToString("\n"))
            }
    }

    /** Installed modules still disabled by the protection, according to the markers on disk. */
    suspend fun protectedModules(): List<String> = withContext(Dispatchers.IO) {
        exec(
            "for m in $MODULE_ROOT/*; do " +
                "[ -f \"\$m/$PROTECTION_MARKER\" ] && [ -f \"\$m/disable\" ] && basename \"\$m\"; done; true"
        ).filter { it.isSafe() }.sorted()
    }

    /** Re-enable a module disabled by the protection. */
    suspend fun reenable(id: String): Boolean = withContext(Dispatchers.IO) {
        id.isSafe() && Shell.cmd(
            "rm -f $MODULE_ROOT/$id/disable $MODULE_ROOT/$id/$PROTECTION_MARKER"
        ).exec().isSuccess
    }

    /** Everything in a report as one text document, to save and share. */
    suspend fun bundle(name: String): String = withContext(Dispatchers.IO) {
        if (!name.isSafe()) return@withContext ""
        val dir = "$REPORTS_DIR/$name"
        val files = exec("cd $dir && find . -type f ! -name new | sort")
        buildString {
            appendLine("Magisk Lambda bootloop report $name")
            for (f in files) {
                appendLine()
                appendLine("===== ${f.removePrefix("./")} =====")
                exec("cat '$dir/${f.removePrefix("./")}'").forEach { appendLine(it) }
            }
        }
    }
}
