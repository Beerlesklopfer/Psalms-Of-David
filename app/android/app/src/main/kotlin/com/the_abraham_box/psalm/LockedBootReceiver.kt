package com.the_abraham_box.psalm

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log

/// Before the first unlock after a restart: the alarms are planned again from the copy in the device-protected storage (the normal
/// storage is still locked then). It starts no service and writes nothing to the normal storage. BootReceiver does the full
/// planning after the unlock.
class LockedBootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != LOCKED_BOOT_COMPLETED) return
        try {
            AlarmScheduler.scheduleFromBootCopy(context)
        } catch (e: Exception) {
            Log.e(TAG, "alarms could not be planned before the unlock", e)
        }
    }

    companion object {
        private const val TAG = "PsalmAlarm"
        private const val LOCKED_BOOT_COMPLETED = "android.intent.action.LOCKED_BOOT_COMPLETED"
    }
}
