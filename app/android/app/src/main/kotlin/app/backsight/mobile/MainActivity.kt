package app.backsight.mobile

import android.content.Intent
import android.os.Bundle
import android.view.WindowManager
import io.flutter.embedding.android.FlutterActivity

class MainActivity : FlutterActivity() {
    private val app get() = BacksightApp.from(this)

    override fun onCreate(savedInstanceState: Bundle?) {
        app.ensureEngine()
        setSecure(app.state.secureScreen)
        super.onCreate(savedInstanceState)
        app.bridge.attach(this)
        val fromRecents = intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0
        if (savedInstanceState == null && !fromRecents) reportAlert(intent)
    }

    override fun getCachedEngineId() = BacksightApp.ENGINE_ID

    override fun shouldDestroyEngineWithHost() = false

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        reportAlert(intent)
    }

    override fun onDestroy() {
        app.bridge.detach(this)
        super.onDestroy()
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        app.bridge.permissions.onResult(requestCode)
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        @Suppress("DEPRECATION")
        super.onActivityResult(requestCode, resultCode, data)
        app.bridge.authenticator.onActivityResult(requestCode, resultCode)
        app.bridge.exporter.onActivityResult(requestCode, resultCode, data?.data)
    }

    fun setSecure(on: Boolean) {
        if (on) {
            window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
        }
    }

    // This activity is exported, so the id may come from any app. Dart only uses it as a lookup key.
    private fun reportAlert(intent: Intent) {
        val id = intent.getStringExtra(Notifications.EXTRA_ALERT_ID) ?: return
        intent.removeExtra(Notifications.EXTRA_ALERT_ID)
        if (id.length <= Notifications.MAX_ID_LENGTH) app.bridge.onAlertOpened(id)
    }
}
