package app.backsight.mobile

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.graphics.drawable.Icon
import android.net.Uri
import android.os.Build

class Notifications(private val context: Context) {
    private val manager = context.getSystemService(NotificationManager::class.java)
    private var title = context.getString(R.string.status_title)
    private var body = context.getString(R.string.status_body)

    init {
        manager.createNotificationChannels(
            listOf(
                NotificationChannel(STATUS, context.getString(R.string.channel_status), NotificationManager.IMPORTANCE_LOW)
                    .apply { setShowBadge(false) },
                NotificationChannel(ALERTS, context.getString(R.string.channel_alerts), NotificationManager.IMPORTANCE_HIGH)
                    .apply {
                        enableVibration(true)
                        vibrationPattern = longArrayOf(0, 400, 200, 400, 200, 700)
                        lockscreenVisibility = Notification.VISIBILITY_PRIVATE
                    },
                NotificationChannel(STOPPED, context.getString(R.string.channel_stopped), NotificationManager.IMPORTANCE_HIGH),
            ),
        )
    }

    fun setStatus(title: String, body: String, visible: Boolean) {
        this.title = title
        this.body = body
        if (visible) manager.notify(STATUS_ID, status())
    }

    /** Kept off the lock screen: whoever picks the phone up need not know the app is running. */
    fun status(): Notification {
        val stop = PendingIntent.getService(
            context,
            0,
            Intent(context, ProtectionService::class.java).setAction(ProtectionService.ACTION_STOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val icon = Icon.createWithResource(context, R.drawable.ic_stat_backsight)
        val stopAction = Notification.Action.Builder(icon, context.getString(R.string.action_stop), stop)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) stopAction.setAuthenticationRequired(true)
        val builder = base(STATUS, title, body)
            .setVisibility(Notification.VISIBILITY_SECRET)
            .setCategory(Notification.CATEGORY_SERVICE)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setContentIntent(open(null))
            .addAction(stopAction.build())
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            builder.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE)
        }
        return builder.build()
    }

    fun alert(id: String, title: String, body: String) {
        val public = base(ALERTS, context.getString(R.string.app_name), context.getString(R.string.alert_public)).build()
        val alert = base(ALERTS, title, body)
            .setStyle(Notification.BigTextStyle().bigText(body))
            .setVisibility(Notification.VISIBILITY_PRIVATE)
            .setPublicVersion(public)
            .setCategory(Notification.CATEGORY_ALARM)
            .setAutoCancel(true)
            .setContentIntent(open(id))
            .build()
        manager.notify(id, ALERT_ID, alert)
    }

    fun cancelAlert(id: String) = manager.cancel(id, ALERT_ID)

    fun cancelAllAlerts() {
        manager.activeNotifications.filter { it.id == ALERT_ID }.forEach { manager.cancel(it.tag, it.id) }
    }

    fun protectionStopped() {
        val notification = base(
            STOPPED,
            context.getString(R.string.stopped_title),
            context.getString(R.string.stopped_body),
        )
            .setVisibility(Notification.VISIBILITY_SECRET)
            .setAutoCancel(true)
            .setContentIntent(open(null))
            .build()
        manager.notify(STOPPED_ID, notification)
    }

    fun clearProtectionStopped() = manager.cancel(STOPPED_ID)

    private fun base(channel: String, title: String, body: String) = Notification.Builder(context, channel)
        .setSmallIcon(R.drawable.ic_stat_backsight)
        .setContentTitle(title)
        .setContentText(body)

    private fun open(alertId: String?): PendingIntent {
        val intent = Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (alertId != null) {
            // The data makes each alert's PendingIntent distinct; extras alone would not.
            intent.setData(Uri.fromParts("backsight", alertId, null)).putExtra(EXTRA_ALERT_ID, alertId)
        }
        return PendingIntent.getActivity(
            context,
            0,
            intent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
    }

    companion object {
        const val STATUS_ID = 1
        const val EXTRA_ALERT_ID = "app.backsight.mobile.ALERT_ID"
        const val MAX_ID_LENGTH = 200
        private const val ALERT_ID = 2
        private const val STOPPED_ID = 3
        private const val STATUS = "status"
        private const val ALERTS = "alerts"
        private const val STOPPED = "stopped"
    }
}
