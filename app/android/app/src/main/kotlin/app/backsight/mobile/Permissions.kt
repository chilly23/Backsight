package app.backsight.mobile

import android.Manifest.permission
import android.app.Activity
import android.app.NotificationManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.SystemClock

/**
 * Asks for one group at a time. Android never says "denied for good" outright; it is inferred
 * when a request comes back refused without the system being willing to ask again.
 */
class Permissions(private val app: BacksightApp) {
    private class Group(val name: String, val required: List<String>, val asked: List<String> = required)

    private class Request(val left: ArrayDeque<Group>, val done: (Map<String, String>) -> Unit) {
        var askedAt = 0L
        var couldExplain = false
    }

    private val groups = buildList {
        // Approximate location is not enough: Android withholds scan results without precise.
        add(
            Group(
                "location",
                listOf(permission.ACCESS_FINE_LOCATION),
                listOf(permission.ACCESS_FINE_LOCATION, permission.ACCESS_COARSE_LOCATION),
            ),
        )
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            add(Group("nearby", listOf(permission.BLUETOOTH_SCAN, permission.NEARBY_WIFI_DEVICES)))
            add(Group("notifications", listOf(permission.POST_NOTIFICATIONS)))
        } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            add(Group("nearby", listOf(permission.BLUETOOTH_SCAN)))
        }
    }

    private var pending: Request? = null
    private var requestCode = FIRST_REQUEST

    fun read(activity: Activity?): Map<String, String> {
        val status = groups.associate { it.name to status(it, activity) }.toMutableMap()
        status.getOrPut("nearby") { status.getValue("location") }
        status.getOrPut("notifications") { if (notificationsOn()) GRANTED else BLOCKED }
        return status
    }

    fun request(activity: Activity?, done: (Map<String, String>) -> Unit) {
        finish(activity)
        if (activity == null) {
            done(read(null))
            return
        }
        pending = Request(ArrayDeque(groups.filterNot(::isGranted)), done)
        askNext(activity)
    }

    fun onResult(code: Int) {
        val request = pending ?: return
        val activity = app.bridge.currentActivity ?: return
        if (code != requestCode) return
        val group = request.left.removeFirstOrNull() ?: return
        val refusedForGood = !isGranted(group) && !canExplain(group, activity) &&
            (request.couldExplain || SystemClock.elapsedRealtime() - request.askedAt < NO_DIALOG_MS)
        app.state.setBlocked(group.name, refusedForGood)
        askNext(activity)
    }

    fun onActivityGone() = finish(null)

    private fun askNext(activity: Activity) {
        val request = pending ?: return
        val group = request.left.firstOrNull()
        if (group == null) {
            finish(activity)
            return
        }
        request.couldExplain = canExplain(group, activity)
        request.askedAt = SystemClock.elapsedRealtime()
        activity.requestPermissions(group.asked.toTypedArray(), ++requestCode)
    }

    private fun finish(activity: Activity?) {
        val request = pending ?: return
        pending = null
        request.done(read(activity))
    }

    private fun status(group: Group, activity: Activity?) = when {
        isGranted(group) -> GRANTED
        activity != null && canExplain(group, activity) -> DENIED
        app.state.isBlocked(group.name) -> BLOCKED
        else -> DENIED
    }

    private fun isGranted(group: Group) =
        group.required.all { app.checkSelfPermission(it) == PackageManager.PERMISSION_GRANTED }

    private fun canExplain(group: Group, activity: Activity) =
        group.required.any(activity::shouldShowRequestPermissionRationale)

    private fun notificationsOn() =
        (app.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager).areNotificationsEnabled()

    companion object {
        const val GRANTED = "granted"
        const val DENIED = "denied"
        const val BLOCKED = "blocked"
        private const val FIRST_REQUEST = 100

        /** Nobody answers a dialog this fast, so none was shown. */
        private const val NO_DIALOG_MS = 350L
    }
}
