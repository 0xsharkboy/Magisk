package com.topjohnwu.magisk.core.model

import android.os.Parcelable
import com.squareup.moshi.FromJson
import com.squareup.moshi.Json
import com.squareup.moshi.JsonClass
import com.squareup.moshi.JsonQualifier
import com.squareup.moshi.ToJson
import kotlinx.parcelize.Parcelize
import java.time.Instant

@JsonClass(generateAdapter = true)
class UpdateJson(
    val magisk: UpdateInfo = UpdateInfo(),
)

@Parcelize
@JsonClass(generateAdapter = true)
data class UpdateInfo(
    val version: String = "",
    val versionCode: Int = -1,
    val link: String = "",
    val note: String = ""
) : Parcelable

@JsonClass(generateAdapter = true)
data class ModuleJson(
    val version: String,
    val versionCode: Int,
    val zipUrl: String,
    val changelog: String,
)

@JsonClass(generateAdapter = true)
data class ReleaseAssets(
    val name: String,
    @param:Json(name = "browser_download_url") val url: String,
)

class DateTimeAdapter {
    @ToJson
    fun toJson(date: Instant): String {
        return date.toString()
    }

    @FromJson
    fun fromJson(date: String): Instant {
        return Instant.parse(date)
    }
}

@JsonClass(generateAdapter = true)
data class Release(
    @param:Json(name = "tag_name") val tag: String,
    val name: String,
    val prerelease: Boolean,
    val assets: List<ReleaseAssets>,
    val body: String,
    @param:Json(name = "created_at") val createdTime: Instant,
) {
    val versionCode: Int get() = parseReleaseVersionCode(tag) ?: -1
}

/**
 * Newest release (by creation time) matching [predicate], ignoring releases whose tag
 * is not a recognized version.
 */
inline fun List<Release>.latestValid(predicate: (Release) -> Boolean): Release? =
    filter { it.versionCode >= 0 }
        .sortedByDescending { it.createdTime }
        .find(predicate)

/**
 * Whether a default-channel user should be moved to the Beta channel: only when a stable
 * release exists ([latestStable] >= 0) and it is older than the installed version.
 */
fun shouldFallBackToBeta(latestStable: Int, installed: Int) = latestStable in 0 until installed

private const val LAMBDA_SUFFIX = "-lambda."
private const val CANARY_PREFIX = "canary-"

/**
 * Parse a release tag into a versionCode, or null if the tag is not recognized.
 * - `v31.1` -> 31100 (upstream)
 * - `v31.1-lambda.1` -> 31101 (Lambda, revision in 1..99)
 * - `canary-31105` -> 31105
 */
fun parseReleaseVersionCode(tag: String): Int? {
    if (tag.startsWith(CANARY_PREFIX)) {
        return tag.removePrefix(CANARY_PREFIX).toIntOrNull()
    }
    if (!tag.startsWith('v')) return null
    val version = tag.drop(1)
    val base = version.substringBefore(LAMBDA_SUFFIX)
    val baseCode = base.toBigDecimalOrNull()
        ?.movePointRight(3)
        ?.let { runCatching { it.intValueExact() }.getOrNull() }
        ?: return null
    if (base == version) return baseCode
    val revision = version.substringAfter(LAMBDA_SUFFIX).toIntOrNull() ?: return null
    if (revision !in 1..99) return null
    return baseCode + revision
}
