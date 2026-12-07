package com.topjohnwu.magisk.core.model

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import java.time.Instant

class ReleaseSelectionTest {
    private fun release(tag: String, day: Long, prerelease: Boolean = false) = Release(
        tag = tag,
        name = tag,
        prerelease = prerelease,
        assets = emptyList(),
        body = "",
        createdTime = Instant.ofEpochSecond(day * 86400),
    )

    @Test
    fun newestMalformedStableTagIsSkipped() {
        val releases = listOf(
            release("v31.1-lambda.1", day = 1),
            release("v31.1-lambda.x", day = 3),
            release("v31.1-lambda.2", day = 2, prerelease = true),
        )
        assertEquals("v31.1-lambda.1", releases.latestValid { !it.prerelease }?.tag)
    }

    @Test
    fun newestValidReleaseWinsRegardlessOfListOrder() {
        val releases = listOf(
            release("v31.1-lambda.1", day = 1),
            release("v31.1-lambda.3", day = 3),
            release("v31.1-lambda.2", day = 2),
        )
        assertEquals("v31.1-lambda.3", releases.latestValid { true }?.tag)
    }

    @Test
    fun onlyMalformedTagsGivesNull() {
        val releases = listOf(release("nightly", day = 1), release("v", day = 2))
        assertNull(releases.latestValid { true })
    }
}
