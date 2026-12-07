package com.topjohnwu.magisk.core.model

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ReleaseVersionCodeTest {
    @Test
    fun lambdaTag() = assertEquals(31101, parseReleaseVersionCode("v31.1-lambda.1"))

    @Test
    fun lambdaTagTwoDigits() = assertEquals(31112, parseReleaseVersionCode("v31.1-lambda.12"))

    @Test
    fun upstreamTag() = assertEquals(31100, parseReleaseVersionCode("v31.1"))

    @Test
    fun canaryTag() = assertEquals(31105, parseReleaseVersionCode("canary-31105"))

    @Test
    fun badRevision() = assertNull(parseReleaseVersionCode("v31.1-lambda.x"))

    @Test
    fun revisionOutOfRange() = assertNull(parseReleaseVersionCode("v31.1-lambda.100"))

    @Test
    fun revisionZero() = assertNull(parseReleaseVersionCode("v31.1-lambda.0"))

    @Test
    fun garbage() {
        assertNull(parseReleaseVersionCode("v"))
        assertNull(parseReleaseVersionCode("lambda-1"))
        assertNull(parseReleaseVersionCode(""))
    }
}
