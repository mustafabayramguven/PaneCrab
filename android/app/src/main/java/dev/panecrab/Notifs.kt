package dev.panecrab

import android.app.ActivityOptions
import android.app.Notification
import android.app.RemoteInput
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** Notification access. Keeps nothing: the list is read again whenever the home screen shows. */
class Notifs : NotificationListenerService() {
    override fun onListenerConnected() {
        live = this
        changed?.invoke()
    }

    override fun onListenerDisconnected() {
        if (live === this) live = null
        changed?.invoke()
    }

    override fun onNotificationPosted(sbn: StatusBarNotification?) {
        changed?.invoke()
    }

    override fun onNotificationRemoved(sbn: StatusBarNotification?) {
        changed?.invoke()
    }

    companion object {
        private var live: Notifs? = null

        /** Set while the home screen is visible. */
        var changed: (() -> Unit)? = null

        private val names = HashMap<String, String>()

        private fun all(): List<StatusBarNotification> = try {
            live?.activeNotifications?.toList().orEmpty()
        } catch (_: Exception) {
            emptyList()
        }

        private fun find(key: String) = all().firstOrNull { it.key == key }

        private fun name(c: Context, pkg: String) = names.getOrPut(pkg) {
            try {
                c.packageManager.getApplicationLabel(c.packageManager.getApplicationInfo(pkg, 0)).toString()
            } catch (_: Exception) {
                pkg.substringAfterLast('.')
            }
        }

        private fun replyAction(n: Notification) = n.actions?.firstOrNull { a -> a.remoteInputs?.any { it.allowFreeFormInput } == true }

        fun read(c: Context): String {
            val list = all().filter { !it.isOngoing && it.packageName != c.packageName }
            val clock = SimpleDateFormat("HH:mm", Locale.ROOT)
            return list
                // a group summary only repeats its children
                .filter { s -> s.notification.flags and Notification.FLAG_GROUP_SUMMARY == 0 || list.none { it !== s && it.groupKey == s.groupKey } }
                .sortedByDescending { it.postTime }
                .mapNotNull { s ->
                    val x = s.notification.extras
                    val title = x.getCharSequence(Notification.EXTRA_TITLE)?.toString()?.trim().orEmpty()
                    val text = x.getCharSequence(Notification.EXTRA_TEXT)?.toString()?.trim().orEmpty()
                    val app = name(c, s.packageName)
                    val body = listOf(title.takeIf { it != app }.orEmpty(), text).filter { it.isNotEmpty() }.joinToString(": ")
                    if (body.isEmpty()) return@mapNotNull null
                    listOf(s.key, s.packageName, app, body, clock.format(Date(s.postTime)), if (replyAction(s.notification) != null) "1" else "0")
                        .joinToString(Core.FS.toString()) { f -> f.map { if (it < ' ') ' ' else it }.joinToString("") }
                }
                .joinToString(Core.RS.toString())
        }

        fun dismiss(key: String) {
            runCatching { live?.cancelNotification(key) }
        }

        fun open(c: Context, key: String) {
            val s = find(key) ?: return
            try {
                s.notification.contentIntent?.send(c, 0, null, null, null, null, options())
                if (s.notification.flags and Notification.FLAG_AUTO_CANCEL != 0) dismiss(key)
            } catch (_: Exception) {
            }
        }

        /** Android 14+ asks the sender to pass on its right to open a screen. */
        private fun options(): Bundle? = if (Build.VERSION.SDK_INT >= 34) {
            ActivityOptions.makeBasic()
                .setPendingIntentBackgroundActivityStartMode(ActivityOptions.MODE_BACKGROUND_ACTIVITY_START_ALLOWED)
                .toBundle()
        } else {
            null
        }

        fun reply(c: Context, key: String, text: String): Boolean {
            val a = find(key)?.notification?.let { replyAction(it) } ?: return false
            return try {
                val i = Intent()
                val values = Bundle()
                a.remoteInputs.filter { it.allowFreeFormInput }.forEach { values.putCharSequence(it.resultKey, text) }
                RemoteInput.addResultsToIntent(a.remoteInputs, i, values)
                a.actionIntent.send(c, 0, i)
                true
            } catch (_: Exception) {
                false
            }
        }
    }
}
