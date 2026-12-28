package app.backsight.mobile

import android.Manifest.permission
import android.content.Context
import android.content.pm.PackageManager
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock

/** One position for the emergency text, whether or not protection is on. */
class Locator(private val context: Context) {
    private val handler = Handler(Looper.getMainLooper())
    private val manager = context.getSystemService(LocationManager::class.java)

    /** Replies once: with the first good fix, or the best one when time is up, or null. */
    fun locate(done: (Map<String, Any>?) -> Unit) {
        val permitted =
            context.checkSelfPermission(permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED
        if (!permitted || manager.getProviders(true).none { it != LocationManager.PASSIVE_PROVIDER }) {
            done(null)
            return
        }
        Search(done).start()
    }

    private inner class Search(private val done: (Map<String, Any>?) -> Unit) : LocationListener {
        private var best: Location? = null
        private var finished = false
        private val timeout = Runnable(::finish)

        fun start() {
            handler.postDelayed(timeout, TIMEOUT_MS)
            manager.listen(context, INTERVAL_MS, this)
        }

        override fun onLocationChanged(location: Location) {
            if (finished || ageMs(location) > STALE_MS) return
            val known = best
            if (known == null || location.accuracy <= known.accuracy) best = location
            if (location.accuracy <= GOOD_METRES) finish()
        }

        private fun finish() {
            if (finished) return
            finished = true
            handler.removeCallbacks(timeout)
            manager.removeUpdates(this)
            done(
                best?.let {
                    mapOf(
                        "t" to System.currentTimeMillis() - ageMs(it),
                        "lat" to it.latitude,
                        "lon" to it.longitude,
                        "acc" to it.accuracy.toDouble(),
                    )
                },
            )
        }

        private fun ageMs(location: Location) =
            SystemClock.elapsedRealtime() - location.elapsedRealtimeNanos / 1_000_000

        // Abstract on Android 10 and earlier, where a missing override crashes.
        @Deprecated("Deprecated in Java")
        override fun onStatusChanged(provider: String?, status: Int, extras: Bundle?) = Unit

        override fun onProviderEnabled(provider: String) = Unit

        override fun onProviderDisabled(provider: String) = Unit
    }

    private companion object {
        const val INTERVAL_MS = 1_000L
        const val TIMEOUT_MS = 6_000L
        const val STALE_MS = 30_000L
        const val GOOD_METRES = 40f
    }
}
