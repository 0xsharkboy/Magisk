package com.topjohnwu.magisk.core

import android.os.Bundle
import com.topjohnwu.magisk.core.base.BaseProvider
import com.topjohnwu.magisk.core.su.SuCallbackHandler
import com.topjohnwu.magisk.view.Notifications

class Provider : BaseProvider() {

    companion object {
        // Magisk Lambda: sent by the daemon at boot-complete when a bootloop report is new
        const val BOOTLOOP = "bootloop"
    }

    override fun call(method: String, arg: String?, extras: Bundle?): Bundle? {
        return when (method) {
            SuCallbackHandler.LOG, SuCallbackHandler.NOTIFY -> {
                SuCallbackHandler.run(context!!, method, extras)
                Bundle.EMPTY
            }
            BOOTLOOP -> {
                Notifications.bootloopReport(extras?.getInt("count") ?: 0)
                Bundle.EMPTY
            }
            else -> Bundle.EMPTY
        }
    }
}
