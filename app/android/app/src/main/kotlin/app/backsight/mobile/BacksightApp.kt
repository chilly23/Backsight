package app.backsight.mobile

import android.app.Application
import android.content.Context
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.embedding.engine.FlutterEngineCache
import io.flutter.embedding.engine.dart.DartExecutor

/**
 * Owns the one Flutter engine. Detection runs in its Dart isolate, so the engine outlives the
 * activity; the foreground service keeps the process alive around it.
 */
class BacksightApp : Application() {
    val events = Events()
    val state by lazy { SavedState(this) }
    val notifications by lazy { Notifications(this) }
    val siren by lazy { Siren(this) }
    lateinit var bridge: NativeBridge
        private set

    override fun onCreate() {
        super.onCreate()
        siren.restoreVolumeAfterCrash()
    }

    /** Created on first use, so that a boot broadcast alone does not start Dart. Main thread only. */
    fun ensureEngine() {
        if (FlutterEngineCache.getInstance().contains(ENGINE_ID)) return
        val engine = FlutterEngine(this)
        bridge = NativeBridge(this, engine.dartExecutor.binaryMessenger)
        engine.addEngineLifecycleListener(
            object : FlutterEngine.EngineLifecycleListener {
                override fun onPreEngineRestart() = siren.stop()

                override fun onEngineWillDestroy() {
                    siren.stop()
                    FlutterEngineCache.getInstance().remove(ENGINE_ID)
                }
            },
        )
        FlutterEngineCache.getInstance().put(ENGINE_ID, engine)
        engine.dartExecutor.executeDartEntrypoint(DartExecutor.DartEntrypoint.createDefault())
    }

    companion object {
        const val ENGINE_ID = "backsight"

        fun from(context: Context) = context.applicationContext as BacksightApp
    }
}
