package app.backsight.mobile

import android.annotation.SuppressLint
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.net.wifi.ScanResult
import android.net.wifi.WifiManager
import android.os.Handler
import android.os.Looper
import android.os.SystemClock

/**
 * Asks for a scan just under Android's limit of four in two minutes, and also takes the results
 * of scans the system runs for itself. Each sighting is passed on once.
 */
@SuppressLint("MissingPermission") // ProtectionService checks the permission before it starts this.
class WifiScanner(private val context: Context, private val events: Events) {
    private val handler = Handler(Looper.getMainLooper())
    private val wifi = context.getSystemService(WifiManager::class.java)
    private val lastSeen = HashMap<String, Long>()

    private val scan = object : Runnable {
        override fun run() {
            @Suppress("DEPRECATION") // There is no replacement.
            wifi?.startScan()
            handler.postDelayed(this, INTERVAL_MS)
        }
    }

    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) = publish()
    }

    fun start() {
        context.registerReceiver(receiver, IntentFilter(WifiManager.SCAN_RESULTS_AVAILABLE_ACTION))
        handler.post(scan)
    }

    fun stop() {
        handler.removeCallbacksAndMessages(null)
        context.unregisterReceiver(receiver)
    }

    private fun publish() {
        val nowMicros = SystemClock.elapsedRealtime() * 1000
        val fresh = wifi?.scanResults.orEmpty().filter {
            it.BSSID != null &&
                nowMicros - it.timestamp < FRESH_MICROS &&
                it.timestamp > (lastSeen[it.BSSID] ?: 0)
        }
        lastSeen.values.removeAll { nowMicros - it > FRESH_MICROS }
        if (fresh.isEmpty()) return
        fresh.forEach { lastSeen[it.BSSID] = it.timestamp }
        events.emit("wifi", "t" to System.currentTimeMillis(), "items" to fresh.map(::describe))
    }

    @Suppress("DEPRECATION") // ScanResult.wifiSsid needs API 33 and adds quotes.
    private fun describe(result: ScanResult) = mapOf(
        "bssid" to result.BSSID.lowercase(),
        "ssid" to result.SSID.orEmpty(),
        "rssi" to result.level,
        "freq" to result.frequency,
        "security" to security(result.capabilities.orEmpty()),
    )

    private fun security(capabilities: String) = when {
        "SAE" in capabilities || "EAP_SUITE_B_192" in capabilities -> "WPA3"
        "OWE" in capabilities -> "OWE"
        "RSN" in capabilities || "WPA2" in capabilities -> "WPA2"
        "WPA" in capabilities -> "WPA"
        "WEP" in capabilities -> "WEP"
        else -> "Open"
    }

    private companion object {
        const val INTERVAL_MS = 31_000L
        const val FRESH_MICROS = 40_000_000L
    }
}
