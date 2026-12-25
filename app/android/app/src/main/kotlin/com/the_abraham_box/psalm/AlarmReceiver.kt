package com.the_abraham_box.psalm

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log
import androidx.core.content.ContextCompat

/// Fired by AlarmManager at the ring time (and at a snooze or a repeat). It starts AlarmRingService, which plays the tone.
class AlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val id = intent.getLongExtra(AlarmScheduler.EXTRA_ID, -1L)
        if (id < 0) return
        val snooze = intent.getBooleanExtra(AlarmScheduler.EXTRA_IS_SNOOZE, false)
        val repeat = intent.getBooleanExtra(AlarmScheduler.EXTRA_IS_REPEAT, false)
        val now = System.currentTimeMillis()
        if (repeat) {
            AlarmScheduler.dropRepeat(context, id)
        } else if (!snooze) {
            AlarmScheduler.afterRing(context, id)
        }
        AlarmScheduler.report(context, id, "ring", now)

        val svc = Intent(context, AlarmRingService::class.java)
            .setAction(AlarmRingService.ACTION_RING)
            .putExtras(intent)
        try {
            ContextCompat.startForegroundService(context, svc)
        } catch (e: Exception) {
            // Android refused the start from the background: this ring is not answered, so it counts as unanswered (repeat or missed).
            Log.e(TAG, "AlarmRingService could not be started", e)
            AlarmScheduler.unanswered(context, AlarmScheduler.specFromIntent(intent), snooze)
        }
    }

    companion object {
        private const val TAG = "PsalmAlarm"
    }
}
