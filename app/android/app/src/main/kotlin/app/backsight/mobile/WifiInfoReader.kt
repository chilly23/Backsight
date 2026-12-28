package app.backsight.mobile

import android.content.Context
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.net.wifi.WifiInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import java.net.Inet4Address

/** The Wi-Fi network this phone is on. Works through a VPN, because it asks for Wi-Fi itself. */
class WifiInfoReader(context: Context) {
    private val handler = Handler(Looper.getMainLooper())
    private val connectivity = context.getSystemService(ConnectivityManager::class.java)
    private val wifi = context.getSystemService(WifiManager::class.java)

    fun read(done: (Map<String, Any?>) -> Unit) = Lookup(done).start()

    private inner class Lookup(private val done: (Map<String, Any?>) -> Unit) {
        private var capabilities: NetworkCapabilities? = null
        private var link: LinkProperties? = null
        private var finished = false
        private val timeout = Runnable { finish() }

        private val callback: ConnectivityManager.NetworkCallback =
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                // Without the flag Android blanks out the network's name.
                object : ConnectivityManager.NetworkCallback(FLAG_INCLUDE_LOCATION_INFO) {
                    override fun onCapabilitiesChanged(network: Network, value: NetworkCapabilities) = got(value)

                    override fun onLinkPropertiesChanged(network: Network, value: LinkProperties) = got(value)
                }
            } else {
                object : ConnectivityManager.NetworkCallback() {
                    override fun onCapabilitiesChanged(network: Network, value: NetworkCapabilities) = got(value)

                    override fun onLinkPropertiesChanged(network: Network, value: LinkProperties) = got(value)
                }
            }

        fun start() {
            val request = NetworkRequest.Builder().addTransportType(NetworkCapabilities.TRANSPORT_WIFI).build()
            handler.postDelayed(timeout, TIMEOUT_MS)
            connectivity.registerNetworkCallback(request, callback, handler)
        }

        private fun got(value: NetworkCapabilities) {
            capabilities = value
            finishIfComplete()
        }

        private fun got(value: LinkProperties) {
            link = value
            finishIfComplete()
        }

        private fun finishIfComplete() {
            if (capabilities != null && link != null) finish()
        }

        private fun finish() {
            if (finished) return
            finished = true
            handler.removeCallbacks(timeout)
            connectivity.unregisterNetworkCallback(callback)
            done(describe(capabilities, link))
        }
    }

    private fun describe(capabilities: NetworkCapabilities?, link: LinkProperties?): Map<String, Any?> {
        val info = if (capabilities == null) null else wifiInfo(capabilities)
        val address = link?.linkAddresses?.firstOrNull { it.address is Inet4Address }
        val active = connectivity.getNetworkCapabilities(connectivity.activeNetwork)
        val gateway = link?.routes?.firstOrNull { it.isDefaultRoute && it.gateway is Inet4Address }?.gateway
        return mapOf(
            "connected" to (link != null),
            "ssid" to info?.ssid?.takeIf { it != UNKNOWN_SSID }?.removeSurrounding("\"")?.ifEmpty { null },
            "bssid" to info?.bssid?.takeIf { it != HIDDEN_BSSID },
            "ip" to address?.address?.hostAddress,
            "gateway" to gateway?.hostAddress,
            "prefix" to address?.prefixLength,
            "dns" to link?.dnsServers.orEmpty().mapNotNull { it.hostAddress },
            "rssi" to info?.rssi?.takeIf { it > NO_RSSI },
            "linkMbps" to info?.linkSpeed?.takeIf { it > 0 },
            "freq" to info?.frequency?.takeIf { it > 0 },
            "vpn" to (active?.hasTransport(NetworkCapabilities.TRANSPORT_VPN) == true),
        )
    }

    @Suppress("DEPRECATION")
    private fun wifiInfo(capabilities: NetworkCapabilities): WifiInfo? =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            capabilities.transportInfo as? WifiInfo
        } else {
            wifi?.connectionInfo
        }

    private companion object {
        const val TIMEOUT_MS = 1_500L
        const val UNKNOWN_SSID = "<unknown ssid>"
        const val HIDDEN_BSSID = "02:00:00:00:00:00"
        const val NO_RSSI = -127
    }
}
