package app.backsight.mobile

import android.app.Activity
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.view.View
import android.view.WindowInsetsController
import android.view.WindowManager.LayoutParams
import android.window.OnBackInvokedDispatcher
import org.json.JSONObject

class MainActivity : Activity() {
    private val app get() = BacksightApp.from(this)
    private lateinit var screen: Screen
    private var secure = false
    private var started = false

    override fun onCreate(savedInstanceState: Bundle?) {
        app.ensureEngine()
        secure = app.state.secureScreen
        applySecure()
        super.onCreate(savedInstanceState)
        drawBehindBars()
        showScreen()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, ::goBack)
        }
        app.bridge.attach(this)
        val fromRecents = intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0
        if (savedInstanceState == null && !fromRecents) reportAlert(intent)
    }

    override fun onStart() {
        super.onStart()
        started = true
        Core.visible(true, SystemClock.elapsedRealtime())
        screen.onResume()
        app.bridge.pump()
    }

    override fun onStop() {
        started = false
        screen.onPause()
        Core.visible(false, SystemClock.elapsedRealtime())
        app.bridge.pump()
        super.onStop()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        reportAlert(intent)
    }

    override fun onDestroy() {
        app.bridge.detach(this)
        super.onDestroy()
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        colourBars()
        screen.describe()
    }

    @Deprecated("Deprecated in Java")
    @Suppress("DEPRECATION", "MissingSuperCall", "GestureBackNavigation")
    override fun onBackPressed() = goBack()

    private fun goBack() {
        if (Core.back()) app.bridge.pump() else finish()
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

    fun redraw() = screen.requestRender()

    fun keyboard(command: JSONObject) = screen.keyboard(command)

    fun setSecure(on: Boolean) {
        if (on == secure) return
        secure = on
        applySecure()
        // A surface takes this on only when it is made.
        screen.onPause()
        showScreen()
        if (!started) screen.onPause()
    }

    private fun applySecure() {
        if (secure) window.addFlags(LayoutParams.FLAG_SECURE) else window.clearFlags(LayoutParams.FLAG_SECURE)
    }

    private fun showScreen() {
        screen = Screen(this)
        screen.setSecure(secure)
        setContentView(screen)
        screen.requestFocus()
    }

    private fun drawBehindBars() {
        @Suppress("DEPRECATION")
        window.statusBarColor = Color.TRANSPARENT
        @Suppress("DEPRECATION")
        window.navigationBarColor = Color.TRANSPARENT
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) window.isNavigationBarContrastEnforced = false
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            window.attributes = window.attributes.apply {
                layoutInDisplayCutoutMode = LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
            }
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) window.setDecorFitsSystemWindows(false)
        colourBars()
    }

    private fun colourBars() {
        val light = !isDark(resources.configuration)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val both = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or
                WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
            window.decorView.windowInsetsController?.setSystemBarsAppearance(if (light) both else 0, both)
            return
        }
        @Suppress("DEPRECATION")
        window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_LAYOUT_STABLE or
            View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or
            View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION or
            if (light) View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR or View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR else 0
    }

    // This activity is exported, so the id may come from any app. The core only looks it up.
    private fun reportAlert(intent: Intent) {
        val id = intent.getStringExtra(Notifications.EXTRA_ALERT_ID) ?: return
        intent.removeExtra(Notifications.EXTRA_ALERT_ID)
        if (id.length <= Notifications.MAX_ID_LENGTH) app.bridge.onAlertOpened(id)
    }

    companion object {
        fun isDark(configuration: Configuration) =
            configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
    }
}
