package app.backsight.mobile

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/** After a reboot or an update, says that protection is off. It cannot be resumed from here. */
class RestartReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_BOOT_COMPLETED && intent.action != Intent.ACTION_MY_PACKAGE_REPLACED) return
        val app = BacksightApp.from(context)
        if (app.state.protectionOn && !ProtectionService.running) app.notifications.protectionStopped()
    }
}
