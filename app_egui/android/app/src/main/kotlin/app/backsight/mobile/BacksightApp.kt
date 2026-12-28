package app.backsight.mobile

import android.app.Application
import android.content.Context

/**
 * Owns the core. Detection runs in it, so it outlives the activity; the foreground service keeps
 * the process alive around it.
 */
class BacksightApp : Application() {
    val events = Events(this)
    val state by lazy { SavedState(this) }
    val notifications by lazy { Notifications(this) }
    val siren by lazy { Siren(this) }
    lateinit var bridge: NativeBridge
        private set

    override fun onCreate() {
        super.onCreate()
        siren.restoreVolumeAfterCrash()
    }

    /** Created on first use, so that a boot broadcast alone does not load it. Main thread only. */
    fun ensureEngine() {
        if (::bridge.isInitialized) return
        bridge = NativeBridge(this)
        bridge.begin()
    }

    companion object {
        fun from(context: Context) = context.applicationContext as BacksightApp
    }
}
