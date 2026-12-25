package com.the_abraham_box.psalm

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/// After a restart (or an update of the app) the alarms are gone from AlarmManager; they are planned again from the stored list.
/// It starts no service: Android 15 does not allow a foreground service to start from a boot receiver.
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        when (intent.action) {
            Intent.ACTION_BOOT_COMPLETED, Intent.ACTION_MY_PACKAGE_REPLACED -> AlarmScheduler.rescheduleStored(context)
        }
    }
}
