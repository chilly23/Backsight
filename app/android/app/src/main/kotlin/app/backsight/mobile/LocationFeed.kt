package app.backsight.mobile

import android.annotation.SuppressLint
import android.content.Context
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.location.LocationRequest
import android.os.Build
import android.os.Bundle
import android.os.Looper
import android.os.SystemClock

/** Position about every fifteen seconds, straight from Android; no Play services. */
@SuppressLint("MissingPermission") // ProtectionService checks the permission before it starts this.
class LocationFeed(private val context: Context, private val events: Events) : LocationListener {
    private val manager = context.getSystemService(LocationManager::class.java)
    private var lastGps = 0L

    fun start() = manager.listen(context, INTERVAL_MS, this)

    fun stop() = manager.removeUpdates(this)

    override fun onLocationChanged(location: Location) {
        val now = SystemClock.elapsedRealtime()
        if (now - location.elapsedRealtimeNanos / 1_000_000 > STALE_MS) return
        if (location.provider == LocationManager.GPS_PROVIDER) {
            lastGps = now
        } else if (location.provider == LocationManager.NETWORK_PROVIDER && lastGps != 0L && now - lastGps < GPS_HOLD_MS) {
            // Mixing in the coarser source would look like movement.
            return
        }
        events.emit(
            "fix",
            "t" to System.currentTimeMillis(),
            "lat" to location.latitude,
            "lon" to location.longitude,
            "acc" to location.accuracy.toDouble(),
            "speed" to location.speed.toDouble(),
        )
    }

    // Abstract on Android 10 and earlier, where a missing override crashes.
    @Deprecated("Deprecated in Java")
    override fun onStatusChanged(provider: String?, status: Int, extras: Bundle?) = Unit

    override fun onProviderEnabled(provider: String) = Unit

    override fun onProviderDisabled(provider: String) = Unit

    private companion object {
        const val INTERVAL_MS = 15_000L
        const val STALE_MS = 60_000L
        const val GPS_HOLD_MS = 45_000L
    }
}

/** Requests on a provider that is switched off come alive when it is switched on. */
@SuppressLint("MissingPermission") // Callers check it.
internal fun LocationManager.listen(context: Context, intervalMs: Long, listener: LocationListener) {
    val available = allProviders
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && LocationManager.FUSED_PROVIDER in available) {
        // Without a stated quality Android may leave GPS off, and the fixes are too coarse to use.
        val request = LocationRequest.Builder(intervalMs)
            .setQuality(LocationRequest.QUALITY_HIGH_ACCURACY)
            .setMinUpdateIntervalMillis(intervalMs)
            .build()
        requestLocationUpdates(LocationManager.FUSED_PROVIDER, request, context.mainExecutor, listener)
        return
    }
    listOf(LocationManager.GPS_PROVIDER, LocationManager.NETWORK_PROVIDER).filter { it in available }.forEach {
        requestLocationUpdates(it, intervalMs, 0f, listener, Looper.getMainLooper())
    }
}
