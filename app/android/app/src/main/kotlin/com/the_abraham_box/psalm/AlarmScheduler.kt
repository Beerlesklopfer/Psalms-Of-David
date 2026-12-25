package com.the_abraham_box.psalm

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.os.Build
import android.os.Handler
import android.os.Looper
import io.flutter.plugin.common.MethodChannel
import org.json.JSONArray
import org.json.JSONObject

/// One alarm as the app hands it over. `nextFireAt` is the next ring in Unix ms, as the server computed it (the server decides
/// times, daylight saving included; nothing is computed here). The phone plans only what the list says.
/// `repeat` is set only by the phone: the one repeat planned 5 minutes after an unanswered ring (never sent by Dart).
data class AlarmSpec(
    val id: Long,
    val nextFireAt: Long,
    val snoozeS: Int,
    val fadeInS: Int,
    val volume: Double,
    val sourceKind: String,
    val sourceId: Long,
    val repeat: Boolean = false,
)

/// Plans the rings with AlarmManager.setAlarmClock. It needs USE_EXACT_ALARM in the manifest (without it Android throws a SecurityException). The list is kept in SharedPreferences,
/// so that BootReceiver can plan it again after a restart. A copy of the list lives in the device-protected storage, so that
/// LockedBootReceiver can plan the rings before the first unlock. Events (ring, snooze, off, missed) go to Dart when the app runs,
/// otherwise they wait in SharedPreferences until Dart takes them (takeEvents).
object AlarmScheduler {
    private const val PREFS = "psalm_alarm"
    private const val BOOT_PREFS = "psalm_alarm_boot"
    private const val KEY_ALARMS = "alarms"
    private const val KEY_EVENTS = "events"
    private const val MAX_EVENTS = 200

    /// The one repeat after an unanswered ring: 5 minutes later, planned on the phone (no network needed).
    const val REPEAT_DELAY_MS = 5 * 60 * 1000L

    const val EXTRA_ID = "alarmId"
    const val EXTRA_FADE_S = "fadeInS"
    const val EXTRA_VOLUME = "volume"
    const val EXTRA_SNOOZE_S = "snoozeS"
    const val EXTRA_SOURCE_KIND = "sourceKind"
    const val EXTRA_SOURCE_ID = "sourceId"
    const val EXTRA_IS_SNOOZE = "isSnooze"
    const val EXTRA_IS_REPEAT = "isRepeat"

    /// Each alarm has its own request code for the ring, the snooze and the repeat, so one never replaces another.
    private const val KIND_RING = 0
    private const val KIND_SNOOZE = 1
    private const val KIND_REPEAT = 2
    private val KINDS = intArrayOf(KIND_RING, KIND_SNOOZE, KIND_REPEAT)

    private fun prefs(ctx: Context): SharedPreferences = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    /// The copy of the list in the device-protected storage (readable before the first unlock). Null below Android 7.
    private fun bootPrefs(ctx: Context): SharedPreferences? {
        if (Build.VERSION.SDK_INT < 24) return null
        return ctx.createDeviceProtectedStorageContext().getSharedPreferences(BOOT_PREFS, Context.MODE_PRIVATE)
    }

    private fun requestCode(id: Long, kind: Int): Int = ((id and 0x3fffffffL).toInt() shl 2) or kind

    private fun kindOf(a: AlarmSpec): Int = if (a.repeat) KIND_REPEAT else KIND_RING

    private fun ringIntent(ctx: Context, a: AlarmSpec, snooze: Boolean): Intent =
        Intent(ctx, AlarmReceiver::class.java)
            .putExtra(EXTRA_ID, a.id)
            .putExtra(EXTRA_FADE_S, a.fadeInS)
            .putExtra(EXTRA_VOLUME, a.volume)
            .putExtra(EXTRA_SNOOZE_S, a.snoozeS)
            .putExtra(EXTRA_SOURCE_KIND, a.sourceKind)
            .putExtra(EXTRA_SOURCE_ID, a.sourceId)
            .putExtra(EXTRA_IS_SNOOZE, snooze)
            .putExtra(EXTRA_IS_REPEAT, a.repeat)

    /// The alarm the ring intent describes (the ring's extras; nextFireAt is not needed for a ring that is already on).
    fun specFromIntent(i: Intent): AlarmSpec = AlarmSpec(
        id = i.getLongExtra(EXTRA_ID, -1L),
        nextFireAt = 0L,
        snoozeS = i.getIntExtra(EXTRA_SNOOZE_S, 540),
        fadeInS = i.getIntExtra(EXTRA_FADE_S, 0),
        volume = i.getDoubleExtra(EXTRA_VOLUME, 1.0),
        sourceKind = i.getStringExtra(EXTRA_SOURCE_KIND) ?: "",
        sourceId = i.getLongExtra(EXTRA_SOURCE_ID, 0L),
        repeat = i.getBooleanExtra(EXTRA_IS_REPEAT, false),
    )

    private fun parse(json: String): List<AlarmSpec> {
        val arr = JSONArray(json)
        return (0 until arr.length()).map { i ->
            val o = arr.getJSONObject(i)
            AlarmSpec(
                id = o.getLong("id"),
                nextFireAt = o.getLong("nextFireAt"),
                snoozeS = o.optInt("snoozeS", 540),
                fadeInS = o.optInt("fadeInS", 0),
                volume = o.optDouble("volume", 1.0),
                sourceKind = o.optString("sourceKind", ""),
                sourceId = o.optLong("sourceId", 0L),
                repeat = o.optBoolean("repeat", false),
            )
        }
    }

    private fun encode(list: List<AlarmSpec>): String {
        val arr = JSONArray()
        list.forEach { a ->
            arr.put(
                JSONObject()
                    .put("id", a.id)
                    .put("nextFireAt", a.nextFireAt)
                    .put("snoozeS", a.snoozeS)
                    .put("fadeInS", a.fadeInS)
                    .put("volume", a.volume)
                    .put("sourceKind", a.sourceKind)
                    .put("sourceId", a.sourceId)
                    .put("repeat", a.repeat)
            )
        }
        return arr.toString()
    }

    @Synchronized
    fun load(ctx: Context): List<AlarmSpec> = try {
        parse(prefs(ctx).getString(KEY_ALARMS, "[]") ?: "[]")
    } catch (e: Exception) {
        emptyList()
    }

    /// Writes the list to the normal storage and its copy to the device-protected storage.
    @Synchronized
    private fun save(ctx: Context, list: List<AlarmSpec>) {
        val json = encode(list)
        prefs(ctx).edit().putString(KEY_ALARMS, json).apply()
        bootPrefs(ctx)?.edit()?.putString(KEY_ALARMS, json)?.apply()
    }

    /// Replaces all alarms: the old ones are cancelled, the new ones planned. Rings in the past are not planned. A planned repeat
    /// (of an unanswered ring) stays: the next sync does not cancel it.
    @Synchronized
    fun scheduleAll(ctx: Context, json: String) {
        val now = System.currentTimeMillis()
        val old = load(ctx)
        old.forEach { cancel(ctx, it.id) }
        val kept = old.filter { it.repeat && it.nextFireAt > now }
        val list = parse(json).filter { it.nextFireAt > now } + kept
        save(ctx, list)
        list.forEach { schedule(ctx, it) }
    }

    @Synchronized
    fun cancelAll(ctx: Context) {
        load(ctx).forEach { cancel(ctx, it.id) }
        save(ctx, emptyList())
    }

    /// Plans the stored alarms again (after a restart or an update of the app). Rings that have passed are dropped.
    @Synchronized
    fun rescheduleStored(ctx: Context) {
        val now = System.currentTimeMillis()
        val list = load(ctx).filter { it.nextFireAt > now }
        save(ctx, list)
        list.forEach { schedule(ctx, it) }
    }

    /// Before the first unlock after a restart: plans the rings from the copy in the device-protected storage. Only AlarmManager is
    /// used; nothing is written to the normal storage, which Android does not open before the unlock.
    @Synchronized
    fun scheduleFromBootCopy(ctx: Context) {
        val raw = try {
            bootPrefs(ctx)?.getString(KEY_ALARMS, null)
        } catch (e: Exception) {
            null
        } ?: return
        val now = System.currentTimeMillis()
        val list = try {
            parse(raw)
        } catch (e: Exception) {
            return
        }
        list.filter { it.nextFireAt > now }.forEach { schedule(ctx, it) }
    }

    fun schedule(ctx: Context, a: AlarmSpec, kind: Int = kindOf(a)) {
        val am = ctx.getSystemService(AlarmManager::class.java) ?: return
        val showIntent = PendingIntent.getActivity(
            ctx, requestCode(a.id, kind),
            Intent(ctx, MainActivity::class.java),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val ringPi = PendingIntent.getBroadcast(
            ctx, requestCode(a.id, kind), ringIntent(ctx, a, kind == KIND_SNOOZE),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        am.setAlarmClock(AlarmManager.AlarmClockInfo(a.nextFireAt, showIntent), ringPi)
    }

    /// Plans the snooze: the same alarm rings again after `snoozeS` seconds. Not stored; the next ring from the server stays as it was.
    fun scheduleSnooze(ctx: Context, a: AlarmSpec) {
        schedule(ctx, a.copy(nextFireAt = System.currentTimeMillis() + a.snoozeS * 1000L, repeat = false), KIND_SNOOZE)
    }

    private fun cancelKind(ctx: Context, id: Long, kind: Int) {
        val am = ctx.getSystemService(AlarmManager::class.java) ?: return
        val pi = PendingIntent.getBroadcast(
            ctx, requestCode(id, kind),
            Intent(ctx, AlarmReceiver::class.java),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_NO_CREATE,
        )
        if (pi != null) {
            am.cancel(pi)
            pi.cancel()
        }
    }

    /// Cancels all planned rings of the alarm: its ring, its snooze and its repeat. The stored list is not changed.
    fun cancel(ctx: Context, id: Long) {
        KINDS.forEach { cancelKind(ctx, id, it) }
    }

    /// After a ring the alarm leaves the phone's list: the server sends the next ring (or nothing, for a one-time alarm) when the app
    /// synchronises. Until then nothing rings for it on the phone. A planned repeat of it is kept.
    @Synchronized
    fun afterRing(ctx: Context, id: Long) {
        save(ctx, load(ctx).filter { !(it.id == id && !it.repeat) })
    }

    /// The repeat has started: it is no longer planned (it rings only once).
    @Synchronized
    fun dropRepeat(ctx: Context, id: Long) {
        save(ctx, load(ctx).filter { !(it.id == id && it.repeat) })
    }

    /// Snooze or off: a planned repeat of this alarm is cancelled.
    @Synchronized
    fun cancelRepeat(ctx: Context, id: Long) {
        cancelKind(ctx, id, KIND_REPEAT)
        dropRepeat(ctx, id)
    }

    /// A ring that nobody answered (no snooze, no off) within 10 minutes, or whose service could not start. The first ring gets one
    /// repeat, planned here 5 minutes later. A repeat that was not answered either is reported as missed and removed from the list.
    /// A snooze ring that is not answered is reported as missed (it was already the second try).
    @Synchronized
    fun unanswered(ctx: Context, a: AlarmSpec, snooze: Boolean) {
        val now = System.currentTimeMillis()
        when {
            a.repeat -> {
                afterRing(ctx, a.id)
                report(ctx, a.id, "missed", now)
            }
            snooze -> report(ctx, a.id, "missed", now)
            else -> {
                val rep = a.copy(nextFireAt = now + REPEAT_DELAY_MS, repeat = true)
                save(ctx, load(ctx).filter { !(it.id == a.id && it.repeat) } + rep)
                schedule(ctx, rep)
            }
        }
    }

    /// Sends an event to Dart if the app runs; otherwise (or if Dart does not take it) it is kept until takeEvents.
    fun report(ctx: Context, id: Long, kind: String, atMs: Long) {
        val ev = JSONObject().put("alarmId", id).put("kind", kind).put("atMs", atMs)
        val sink = MainActivity.sink
        val app = ctx.applicationContext
        if (sink == null) {
            storeEvent(app, ev)
            return
        }
        Handler(Looper.getMainLooper()).post {
            sink.invokeMethod("event", ev.toString(), object : MethodChannel.Result {
                override fun success(result: Any?) {}
                override fun error(errorCode: String, errorMessage: String?, errorDetails: Any?) = storeEvent(app, ev)
                override fun notImplemented() = storeEvent(app, ev)
            })
        }
    }

    @Synchronized
    private fun storeEvent(ctx: Context, ev: JSONObject) {
        val arr = try {
            JSONArray(prefs(ctx).getString(KEY_EVENTS, "[]") ?: "[]")
        } catch (e: Exception) {
            JSONArray()
        }
        arr.put(ev)
        while (arr.length() > MAX_EVENTS) arr.remove(0)
        prefs(ctx).edit().putString(KEY_EVENTS, arr.toString()).apply()
    }

    /// The stored events as a JSON array; they are removed from the store.
    @Synchronized
    fun takeEvents(ctx: Context): String {
        val raw = prefs(ctx).getString(KEY_EVENTS, "[]") ?: "[]"
        prefs(ctx).edit().remove(KEY_EVENTS).apply()
        return raw
    }
}
