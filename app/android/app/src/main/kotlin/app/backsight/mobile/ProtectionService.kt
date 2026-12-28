package app.backsight.mobile

import android.Manifest.permission
import android.annotation.SuppressLint
import android.app.AppOpsManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.os.Process

/** Keeps the process, and with it the Dart isolate, alive and feeds it what the radios hear. */
class ProtectionService : Service() {
    private val app get() = BacksightApp.from(this)
    private var ble: BleScanner? = null
    private var wifi: WifiScanner? = null
    private var location: LocationFeed? = null
    private var wakeLock: PowerManager.WakeLock? = null

    private val checkLocation = Runnable(::stopIfLocationWithheld)

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            if (running) {
                halt()
                app.events.emit("stopped")
            } else {
                stopSelf()
            }
            return START_NOT_STICKY
        }
        if (running) {
            settleStart(null)
            return START_STICKY
        }
        // After a permission is taken away, Android ends the process and then restarts the service.
        if (!isPermitted() || !enterForeground()) return refuse(intent)
        try {
            begin()
        } catch (_: SecurityException) {
            halt()
            return refuse(intent)
        }
        if (intent == null) main.postDelayed(checkLocation, LOCATION_CHECK_MS)
        settleStart(null)
        return START_STICKY
    }

    private fun refuse(intent: Intent?): Int {
        // Only a restart by the system goes unseen; otherwise Dart shows the error.
        if (intent == null) app.notifications.protectionStopped()
        app.state.protectionOn = false
        stopSelf()
        settleStart("Android did not allow protection to start")
        return START_NOT_STICKY
    }

    private fun isPermitted(): Boolean {
        val needed = buildList {
            add(permission.ACCESS_FINE_LOCATION)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) add(permission.BLUETOOTH_SCAN)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) add(permission.NEARBY_WIFI_DEVICES)
        }
        return needed.all { checkSelfPermission(it) == PackageManager.PERMISSION_GRANTED }
    }

    override fun onDestroy() {
        end()
        super.onDestroy()
    }

    private fun enterForeground(): Boolean {
        val notification = app.notifications.status()
        return try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                val types = ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION or
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE
                startForeground(Notifications.STATUS_ID, notification, types)
            } else {
                startForeground(Notifications.STATUS_ID, notification)
            }
            true
        } catch (_: SecurityException) {
            false
        } catch (_: IllegalStateException) {
            // ForegroundServiceStartNotAllowedException on Android 12 and later.
            false
        }
    }

    // Held for as long as the user keeps protection on; the Dart timers depend on it.
    @SuppressLint("WakelockTimeout")
    private fun begin() {
        instance = this
        app.state.protectionOn = true
        app.notifications.clearProtectionStopped()
        app.ensureEngine()
        wakeLock = getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "backsight:protection")
            .apply { acquire() }
        // Assigned before they start, so that end() can undo a start that fails halfway.
        ble = BleScanner(this, app.events)
        ble?.start()
        wifi = WifiScanner(this, app.events)
        wifi?.start()
        location = LocationFeed(this, app.events)
        location?.start()
        app.bridge.emitState()
    }

    private fun end() {
        if (instance !== this) return
        main.removeCallbacks(checkLocation)
        instance = null
        ble?.stop()
        wifi?.stop()
        location?.stop()
        wakeLock?.release()
        app.bridge.emitState()
    }

    /**
     * A service that Android restarts by itself can come back without access to location, and then
     * hears nothing without any error. Saying so beats looking protected.
     */
    private fun stopIfLocationWithheld() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return
        val mode = getSystemService(AppOpsManager::class.java)
            .unsafeCheckOpNoThrow(AppOpsManager.OPSTR_FINE_LOCATION, Process.myUid(), packageName)
        if (mode == AppOpsManager.MODE_ALLOWED) return
        halt()
        app.notifications.protectionStopped()
    }

    private fun halt() {
        app.state.protectionOn = false
        end()
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    companion object {
        const val ACTION_STOP = "app.backsight.mobile.STOP"
        private const val START_TIMEOUT_MS = 8_000L
        private const val LOCATION_CHECK_MS = 10_000L

        private val main = Handler(Looper.getMainLooper())
        private val timeout = Runnable { settleStart("Protection did not start in time") }

        @SuppressLint("StaticFieldLeak") // Cleared in end().
        private var instance: ProtectionService? = null
        private var onStarted: ((String?) -> Unit)? = null

        val running get() = instance != null

        /** Calls [done] with null once protection is on, or with what went wrong. */
        fun start(context: Context, done: (String?) -> Unit) {
            settleStart("Started again")
            if (running) {
                done(null)
                return
            }
            onStarted = done
            main.postDelayed(timeout, START_TIMEOUT_MS)
            try {
                // Plain startService: it is only allowed with the app on screen, which is also when
                // a location service may start, and it does not crash the app if that is refused.
                context.startService(Intent(context, ProtectionService::class.java))
            } catch (_: IllegalStateException) {
                settleStart("Open Backsight to start protection")
            }
        }

        fun stop() {
            instance?.halt()
        }

        private fun settleStart(error: String?) {
            main.removeCallbacks(timeout)
            val done = onStarted ?: return
            onStarted = null
            done(error)
        }
    }
}
