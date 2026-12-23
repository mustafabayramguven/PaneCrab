package dev.panecrab

import android.app.ActivityManager
import android.app.ActivityOptions
import android.app.AlarmManager
import android.app.AppOpsManager
import android.app.NotificationManager
import android.app.role.RoleManager
import android.app.usage.UsageEvents
import android.app.usage.UsageStatsManager
import android.content.ActivityNotFoundException
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.LauncherActivityInfo
import android.content.pm.LauncherApps
import android.graphics.Bitmap
import android.graphics.Canvas
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.TrafficStats
import android.net.Uri
import android.os.BatteryManager
import android.os.Build
import android.os.Process
import android.os.SystemClock
import android.os.UserManager
import android.provider.Settings
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale

/** Everything read from or asked of Android. Nothing here needs root. */
class Phone(private val c: Context) {
    val launcher: LauncherApps = c.getSystemService(LauncherApps::class.java)
    private val users = c.getSystemService(UserManager::class.java)
    private val tr = Locale("tr")
    private val clock = SimpleDateFormat("HH:mm", tr)
    private val day = SimpleDateFormat("d MMM EEEE", tr)

    @Volatile private var known: Map<String, LauncherActivityInfo> = emptyMap()

    private fun row(vararg v: Any) = v.joinToString(Core.FS.toString()) { s ->
        s.toString().map { if (it < ' ') ' ' else it }.joinToString("")
    }

    /** Slow with many apps: call off the main thread. */
    fun readApps(): String {
        val found = LinkedHashMap<String, LauncherActivityInfo>()
        for (u in launcher.profiles) {
            val serial = users.getSerialNumberForUser(u)
            val list = try {
                launcher.getActivityList(null, u)
            } catch (_: Exception) {
                emptyList()
            }
            for (a in list) {
                if (a.componentName.packageName != c.packageName) found[a.componentName.flattenToString() + "#" + serial] = a
            }
        }
        known = found
        return found.entries.joinToString(Core.RS.toString()) { (id, a) ->
            val i = a.applicationInfo
            row(id, a.label, i.category, if (i.flags and ApplicationInfo.FLAG_SYSTEM != 0) 1 else 0)
        }
    }

    fun open(id: String, from: GridView): Boolean {
        val a = known[id] ?: return false
        return try {
            val o = ActivityOptions.makeClipRevealAnimation(from, 0, from.touchY.toInt(), from.width, 1)
            launcher.startMainActivity(a.componentName, a.user, null, o.toBundle())
            true
        } catch (_: Exception) {
            false
        }
    }

    fun info(id: String) {
        val a = known[id] ?: return
        runCatching { launcher.startAppDetailsActivity(a.componentName, a.user, null, null) }
    }

    fun uninstall(id: String) {
        val a = known[id] ?: return
        start(Intent(Intent.ACTION_DELETE, Uri.fromParts("package", a.componentName.packageName, null)).putExtra(Intent.EXTRA_USER, a.user))
    }

    /** Android only answers the default launcher. */
    fun shortcuts(id: String): String {
        val a = known[id] ?: return ""
        return try {
            val q = LauncherApps.ShortcutQuery().setPackage(a.componentName.packageName)
                .setQueryFlags(LauncherApps.ShortcutQuery.FLAG_MATCH_DYNAMIC or LauncherApps.ShortcutQuery.FLAG_MATCH_MANIFEST)
            launcher.getShortcuts(q, a.user).orEmpty().filter { it.isEnabled }.sortedBy { it.rank }
                .joinToString(Core.RS.toString()) { row(it.id, it.shortLabel ?: it.longLabel ?: it.id) }
        } catch (_: Exception) {
            ""
        }
    }

    fun openShortcut(id: String, shortcut: String) {
        val a = known[id] ?: return
        runCatching { launcher.startShortcut(a.componentName.packageName, shortcut, null, null, a.user) }
    }

    fun icon(id: String): IntArray? {
        val a = known[id] ?: return null
        return try {
            val big = Bitmap.createBitmap(128, 128, Bitmap.Config.ARGB_8888)
            a.getIcon(0).apply { setBounds(0, 0, 128, 128) }.draw(Canvas(big))
            val small = Bitmap.createScaledBitmap(Bitmap.createScaledBitmap(big, 64, 64, true), 32, 32, true)
            IntArray(32 * 32).also { small.getPixels(it, 0, 32, 0, 0, 32, 32) }
        } catch (_: Exception) {
            null
        }
    }

    // ------------------------------------------------------------------ usage

    fun canReadUsage(): Boolean {
        val ops = c.getSystemService(AppOpsManager::class.java)
        return ops.unsafeCheckOpNoThrow(AppOpsManager.OPSTR_GET_USAGE_STATS, Process.myUid(), c.packageName) == AppOpsManager.MODE_ALLOWED
    }

    /** Screen time since midnight and last use in the past two days. Call off the main thread. */
    fun readUsage(): String {
        val now = System.currentTimeMillis()
        val midnight = Calendar.getInstance().apply {
            set(Calendar.HOUR_OF_DAY, 0)
            set(Calendar.MINUTE, 0)
            set(Calendar.SECOND, 0)
            set(Calendar.MILLISECOND, 0)
        }.timeInMillis
        val ms = HashMap<String, Long>()
        val last = HashMap<String, Long>()
        var front: String? = null
        var since = 0L
        fun close(t: Long) {
            val p = front ?: return
            ms[p] = (ms[p] ?: 0) + (t - maxOf(since, midnight)).coerceAtLeast(0)
            last[p] = t
            front = null
        }
        val events = c.getSystemService(UsageStatsManager::class.java).queryEvents(now - 48 * 3_600_000L, now) ?: return ""
        val e = UsageEvents.Event()
        while (events.getNextEvent(e)) {
            when (e.eventType) {
                UsageEvents.Event.ACTIVITY_RESUMED -> {
                    close(e.timeStamp)
                    front = e.packageName
                    since = e.timeStamp
                }
                UsageEvents.Event.ACTIVITY_PAUSED -> if (e.packageName == front) close(e.timeStamp)
                UsageEvents.Event.SCREEN_NON_INTERACTIVE, UsageEvents.Event.DEVICE_SHUTDOWN -> close(e.timeStamp)
            }
        }
        return last.keys.filter { it != c.packageName }.joinToString(Core.RS.toString()) { row(it, ms[it] ?: 0, last[it] ?: 0) }
    }

    // ------------------------------------------------------------------ system pane

    private var bytes = -1L
    private var bytesAt = 0L

    fun sample() {
        val b = c.getSystemService(BatteryManager::class.java)
        val m = ActivityManager.MemoryInfo()
        c.getSystemService(ActivityManager::class.java).getMemoryInfo(m)
        val now = Date()
        val alarm = c.getSystemService(AlarmManager::class.java).nextAlarmClock?.triggerTime
        val gb = 1024f * 1024f * 1024f
        Core.sys(
            clock.format(now),
            day.format(now).lowercase(tr),
            if (alarm == null) "" else clock.format(Date(alarm)),
            network(),
            b.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY).coerceIn(0, 100),
            b.isCharging,
            (m.totalMem - m.availMem) / gb,
            m.totalMem / gb,
        )
        val total = TrafficStats.getTotalRxBytes() + TrafficStats.getTotalTxBytes()
        val at = SystemClock.elapsedRealtime()
        if (bytes >= 0 && at > bytesAt) Core.net((total - bytes).coerceAtLeast(0) * 1000 / (at - bytesAt))
        bytes = total
        bytesAt = at
    }

    /** Forget the counter, so a pause does not show as one big spike. */
    fun pause() {
        bytes = -1
    }

    private fun network(): String {
        val m = c.getSystemService(ConnectivityManager::class.java)
        val n = m.getNetworkCapabilities(m.activeNetwork) ?: return "yok"
        return when {
            n.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> "wifi"
            n.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> "mobil"
            n.hasTransport(NetworkCapabilities.TRANSPORT_VPN) -> "vpn"
            else -> "var"
        }
    }

    // ------------------------------------------------------------------ permissions and settings

    fun perms() = Core.perms(
        c.getSystemService(RoleManager::class.java).isRoleHeld(RoleManager.ROLE_HOME),
        c.getSystemService(NotificationManager::class.java).isNotificationListenerAccessGranted(ComponentName(c, Notifs::class.java)),
        canReadUsage(),
    )

    fun settings(which: String) {
        val self = Uri.fromParts("package", c.packageName, null)
        when (which) {
            "home" -> start(Intent(Settings.ACTION_HOME_SETTINGS))
            "notif" -> {
                val exact = Build.VERSION.SDK_INT >= 30 && start(
                    Intent(Settings.ACTION_NOTIFICATION_LISTENER_DETAIL_SETTINGS)
                        .putExtra(Settings.EXTRA_NOTIFICATION_LISTENER_COMPONENT_NAME, ComponentName(c, Notifs::class.java).flattenToString()),
                )
                if (!exact) start(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS))
            }
            "usage" -> if (!start(Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS, self))) start(Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS))
            "wifi" -> if (!start(Intent(Settings.Panel.ACTION_INTERNET_CONNECTIVITY))) start(Intent(Settings.ACTION_WIFI_SETTINGS))
            "self" -> start(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, self))
            else -> start(Intent(Settings.ACTION_SETTINGS))
        }
    }

    private fun start(i: Intent): Boolean = try {
        c.startActivity(i)
        true
    } catch (_: ActivityNotFoundException) {
        false
    } catch (_: SecurityException) {
        false
    }
}
