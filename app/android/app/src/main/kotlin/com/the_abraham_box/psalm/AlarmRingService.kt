package com.the_abraham_box.psalm

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.media.MediaPlayer
import android.media.RingtoneManager
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import androidx.core.app.NotificationCompat
import android.util.Log

/// The ringing: a foreground service (media playback) with the notification and its two buttons. It plays the alarm tone on the
/// alarm stream and raises the volume over fadeInS. Snooze and off are reported to Dart (or kept until Dart takes them).
class AlarmRingService : Service() {
    private val handler = Handler(Looper.getMainLooper())
    private var player: MediaPlayer? = null
    private var wakeLock: PowerManager.WakeLock? = null
    private var rampRunnable: Runnable? = null

    private var alarmId = -1L
    private var fadeInS = 0
    private var volume = 1.0
    private var snoozeS = 540
    private var sourceKind = ""
    private var sourceId = 0L
    private var isSnooze = false
    private var isRepeat = false
    /// True after Dart took over the music: the tone is silent, the notification buttons still work.
    private var silenced = false

    private val autoStop = Runnable {
        // Nobody reacted within the limit: the ring is unanswered (repeat once, or missed).
        unanswered()
        finishRing()
    }

    private fun spec() = AlarmSpec(alarmId, 0L, snoozeS, fadeInS, volume, sourceKind, sourceId, isRepeat)

    /// A ring without a reaction. If Dart has taken over the music, the ring counts as handled (as before).
    private fun unanswered() {
        if (alarmId >= 0 && !silenced) AlarmScheduler.unanswered(applicationContext, spec(), snooze = isSnooze)
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_RING -> ring(intent)
            ACTION_SNOOZE -> snooze()
            ACTION_DISMISS -> dismiss()
            ACTION_SILENCE -> silence()
            else -> if (!active) stopSelf()
        }
        return START_NOT_STICKY
    }

    private fun ring(intent: Intent) {
        alarmId = intent.getLongExtra(AlarmScheduler.EXTRA_ID, -1L)
        fadeInS = intent.getIntExtra(AlarmScheduler.EXTRA_FADE_S, 0)
        volume = intent.getDoubleExtra(AlarmScheduler.EXTRA_VOLUME, 1.0).coerceIn(0.0, 1.0)
        snoozeS = intent.getIntExtra(AlarmScheduler.EXTRA_SNOOZE_S, 540)
        sourceKind = intent.getStringExtra(AlarmScheduler.EXTRA_SOURCE_KIND) ?: ""
        sourceId = intent.getLongExtra(AlarmScheduler.EXTRA_SOURCE_ID, 0L)
        isSnooze = intent.getBooleanExtra(AlarmScheduler.EXTRA_IS_SNOOZE, false)
        isRepeat = intent.getBooleanExtra(AlarmScheduler.EXTRA_IS_REPEAT, false)
        silenced = false
        active = true

        // startForeground must come within seconds of the start, before anything else can fail.
        startInForeground(buildNotification())
        if (wakeLock == null) {
            wakeLock = (getSystemService(Context.POWER_SERVICE) as PowerManager)
                .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "psalm:alarm").apply { acquire(RING_LIMIT_MS) }
        }
        MainActivity.setRingLock(true)
        startTone()
        handler.removeCallbacks(autoStop)
        handler.postDelayed(autoStop, RING_LIMIT_MS)
    }

    private fun startTone() {
        stopTone()
        val uri: Uri = RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM)
            ?: RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE)
            ?: RingtoneManager.getDefaultUri(RingtoneManager.TYPE_NOTIFICATION)
            ?: return
        try {
            player = MediaPlayer().apply {
                setAudioAttributes(
                    AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_ALARM)
                        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                        .build()
                )
                setDataSource(applicationContext, uri)
                isLooping = true
                setVolume(0f, 0f)
                prepare()
                start()
            }
            rampTo(volume, fadeInS * 1000L)
        } catch (e: Exception) {
            Log.e(TAG, "alarm tone could not be played", e)
            stopTone()
        }
    }

    /// Raises the volume from 0 to the target over fadeMs (in steps of 200 ms); without a fade it is set at once.
    private fun rampTo(target: Double, fadeMs: Long) {
        rampRunnable?.let { handler.removeCallbacks(it) }
        val startedAt = SystemClock.elapsedRealtime()
        val step = object : Runnable {
            override fun run() {
                val p = player ?: return
                val frac = if (fadeMs <= 0) 1.0 else ((SystemClock.elapsedRealtime() - startedAt).toDouble() / fadeMs).coerceIn(0.0, 1.0)
                val v = (target * frac).toFloat()
                try {
                    p.setVolume(v, v)
                } catch (e: Exception) {
                    return
                }
                if (frac < 1.0) handler.postDelayed(this, 200)
            }
        }
        rampRunnable = step
        step.run()
    }

    private fun stopTone() {
        rampRunnable?.let { handler.removeCallbacks(it) }
        rampRunnable = null
        player?.let {
            try {
                it.stop()
            } catch (e: Exception) {
                // already stopped
            }
            it.release()
        }
        player = null
    }

    /// Dart has started the music: the tone goes silent, the service and its buttons stay.
    private fun silence() {
        if (!active) return
        silenced = true
        stopTone()
        postNotification(buildNotification())
    }

    private fun snooze() {
        if (!active) return
        AlarmScheduler.cancelRepeat(applicationContext, alarmId)
        AlarmScheduler.scheduleSnooze(applicationContext, spec())
        AlarmScheduler.report(applicationContext, alarmId, "snooze", System.currentTimeMillis())
        finishRing()
    }

    private fun dismiss() {
        if (!active) return
        AlarmScheduler.cancelRepeat(applicationContext, alarmId)
        AlarmScheduler.report(applicationContext, alarmId, "off", System.currentTimeMillis())
        finishRing()
    }

    private fun finishRing() {
        handler.removeCallbacks(autoStop)
        stopTone()
        wakeLock?.let { if (it.isHeld) it.release() }
        wakeLock = null
        active = false
        MainActivity.setRingLock(false)
        if (Build.VERSION.SDK_INT >= 24) {
            stopForeground(STOP_FOREGROUND_REMOVE)
        } else {
            @Suppress("DEPRECATION")
            stopForeground(true)
        }
        stopSelf()
    }

    override fun onDestroy() {
        handler.removeCallbacks(autoStop)
        // The system ended the service while the ring was on, without a reaction: unanswered.
        if (active) unanswered()
        stopTone()
        wakeLock?.let { if (it.isHeld) it.release() }
        wakeLock = null
        active = false
        MainActivity.setRingLock(false)
        super.onDestroy()
    }

    private fun startInForeground(n: Notification) {
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(NOTIFICATION_ID, n, android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
        } else {
            startForeground(NOTIFICATION_ID, n)
        }
    }

    private fun postNotification(n: Notification) {
        getSystemService(NotificationManager::class.java)?.notify(NOTIFICATION_ID, n)
    }

    private fun buildNotification(): Notification {
        ensureChannel()
        val open = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val snooze = PendingIntent.getService(
            this, 1, Intent(this, AlarmRingService::class.java).setAction(ACTION_SNOOZE),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val off = PendingIntent.getService(
            this, 2, Intent(this, AlarmRingService::class.java).setAction(ACTION_DISMISS),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
            .setContentTitle(getString(R.string.alarm_default_title))
            .setContentText(getString(if (silenced) R.string.alarm_playing else R.string.alarm_ringing))
            .setCategory(NotificationCompat.CATEGORY_ALARM)
            .setPriority(NotificationCompat.PRIORITY_MAX)
            .setOngoing(true)
            .setContentIntent(open)
            .setFullScreenIntent(open, true)
            .addAction(0, getString(R.string.alarm_snooze), snooze)
            .addAction(0, getString(R.string.alarm_off), off)
            .build()
    }

    private fun ensureChannel() {
        if (Build.VERSION.SDK_INT < 26) return
        val nm = getSystemService(NotificationManager::class.java) ?: return
        if (nm.getNotificationChannel(CHANNEL_ID) != null) return
        // The sound is the alarm stream played by this service, not the channel's sound.
        nm.createNotificationChannel(
            NotificationChannel(CHANNEL_ID, getString(R.string.alarm_channel_name), NotificationManager.IMPORTANCE_HIGH).apply {
                setSound(null, null)
                enableVibration(false)
            }
        )
    }

    companion object {
        private const val TAG = "PsalmAlarm"
        const val ACTION_RING = "com.the_abraham_box.psalm.alarm.RING"
        const val ACTION_SNOOZE = "com.the_abraham_box.psalm.alarm.SNOOZE"
        const val ACTION_DISMISS = "com.the_abraham_box.psalm.alarm.DISMISS"
        const val ACTION_SILENCE = "com.the_abraham_box.psalm.alarm.SILENCE"
        private const val CHANNEL_ID = "alarm_ring"
        private const val NOTIFICATION_ID = 4712
        /// The ring ends by itself after this long without a reaction (10 minutes).
        private const val RING_LIMIT_MS = 10 * 60 * 1000L

        /// True while a ring is on (set by the service, read by MainActivity for the lock screen).
        @Volatile
        var active = false
            private set
    }
}
