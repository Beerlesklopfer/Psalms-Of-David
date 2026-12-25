package com.the_abraham_box.psalm

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.view.WindowManager
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import com.ryanheise.audioservice.AudioServiceActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel

/// The activity of the audio service (it keeps the engine for playback with the screen locked). It also asks for the permission to
/// show the notification with the playback controls (Android 13 and later); playback works without it.
class MainActivity : AudioServiceActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        current = this
        // Opened by the full-screen intent of a ring: show over the lock screen while it rings.
        applyRingLock(AlarmRingService.active)
    }

    override fun onDestroy() {
        if (current === this) current = null
        super.onDestroy()
    }

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        val alarm = MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "psalm/alarm")
        sink = alarm
        alarm.setMethodCallHandler { call, result ->
            when (call.method) {
                "scheduleAll" -> {
                    AlarmScheduler.scheduleAll(applicationContext, call.arguments as String)
                    result.success(null)
                }
                "cancelAll" -> {
                    AlarmScheduler.cancelAll(applicationContext)
                    result.success(null)
                }
                "stopRing" -> {
                    if (AlarmRingService.active) {
                        startService(
                            android.content.Intent(this, AlarmRingService::class.java)
                                .setAction(AlarmRingService.ACTION_SILENCE)
                        )
                    }
                    result.success(null)
                }
                "takeEvents" -> result.success(AlarmScheduler.takeEvents(applicationContext))
                else -> result.notImplemented()
            }
        }
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "com.the-abraham-box.psalm/notifications").setMethodCallHandler { call, result ->
            when (call.method) {
                "request" -> {
                    if (Build.VERSION.SDK_INT >= 33 &&
                        ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
                    ) {
                        ActivityCompat.requestPermissions(this, arrayOf(Manifest.permission.POST_NOTIFICATIONS), 4711)
                    }
                    result.success(null)
                }
                // The name the person gave the device ("Jörgs Pixel"), as the system settings show it; none on a device that has not got one.
                "deviceName" -> {
                    val name = try {
                        Settings.Global.getString(contentResolver, "device_name")
                    } catch (e: Exception) {
                        null
                    } ?: try {
                        Settings.Secure.getString(contentResolver, "bluetooth_name")
                    } catch (e: Exception) {
                        null
                    }
                    result.success(name)
                }
                else -> result.notImplemented()
            }
        }
    }

    override fun cleanUpFlutterEngine(flutterEngine: FlutterEngine) {
        sink = null
        super.cleanUpFlutterEngine(flutterEngine)
    }

    /// Lock-screen flags, set only while a ring is on; they are cleared again when it ends.
    private fun applyRingLock(on: Boolean) {
        if (Build.VERSION.SDK_INT >= 27) {
            setShowWhenLocked(on)
            setTurnScreenOn(on)
        } else {
            @Suppress("DEPRECATION")
            val flags = WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED or WindowManager.LayoutParams.FLAG_TURN_SCREEN_ON
            if (on) window.addFlags(flags) else window.clearFlags(flags)
        }
    }

    companion object {
        /// The channel to Dart while the engine of the activity runs; null otherwise (events are then kept natively).
        @Volatile
        var sink: MethodChannel? = null
            private set

        @Volatile
        private var current: MainActivity? = null

        /// Called by the ring service when a ring starts or ends.
        fun setRingLock(on: Boolean) {
            val activity = current ?: return
            activity.runOnUiThread { activity.applyRingLock(on) }
        }
    }
}
