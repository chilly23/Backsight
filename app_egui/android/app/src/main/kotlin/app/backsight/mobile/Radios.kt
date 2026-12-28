package app.backsight.mobile

import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.location.LocationManager
import android.net.wifi.WifiManager
import android.os.Build

/** Which radios are on, and a callback when that changes. */
class Radios(private val context: Context) {
    private val bluetooth = context.getSystemService(BluetoothManager::class.java)?.adapter
    private val wifi = context.getSystemService(WifiManager::class.java)
    private val location = context.getSystemService(LocationManager::class.java)

    fun read(): Map<String, Boolean> = mapOf(
        "bluetooth" to (bluetooth?.isEnabled == true),
        "wifi" to wifiCanScan(),
        "location" to locationOn(),
    )

    /** For the life of the process. */
    fun watch(onChange: () -> Unit) {
        var last = read()
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) {
                val now = read()
                if (now == last) return
                last = now
                onChange()
            }
        }
        // All protected broadcasts, so no export flag is needed.
        val filter = IntentFilter(BluetoothAdapter.ACTION_STATE_CHANGED).apply {
            addAction(WifiManager.WIFI_STATE_CHANGED_ACTION)
            addAction(LocationManager.PROVIDERS_CHANGED_ACTION)
            addAction(LocationManager.MODE_CHANGED_ACTION)
        }
        context.registerReceiver(receiver, filter)
    }

    // Android can keep scanning for networks while Wi-Fi itself is switched off.
    @Suppress("DEPRECATION")
    private fun wifiCanScan() = wifi != null && (wifi.isWifiEnabled || wifi.isScanAlwaysAvailable)

    private fun locationOn(): Boolean {
        val manager = location ?: return false
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) return manager.isLocationEnabled
        return manager.isProviderEnabled(LocationManager.GPS_PROVIDER) ||
            manager.isProviderEnabled(LocationManager.NETWORK_PROVIDER)
    }
}
