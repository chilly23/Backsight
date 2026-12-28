package app.backsight.mobile

import io.flutter.plugin.common.EventChannel

/** Events for Dart, held in a bounded queue while nobody listens. Main thread only. */
class Events : EventChannel.StreamHandler {
    private val waiting = ArrayDeque<Map<String, Any?>>()
    private var sink: EventChannel.EventSink? = null

    val hasListener get() = sink != null

    fun emit(type: String, vararg fields: Pair<String, Any?>) {
        val event = mapOf("type" to type, *fields)
        sink?.let {
            it.success(event)
            return
        }
        if (waiting.size >= MAX_WAITING) waiting.removeFirst()
        waiting.addLast(event)
    }

    override fun onListen(arguments: Any?, events: EventChannel.EventSink) {
        sink = events
        while (waiting.isNotEmpty()) events.success(waiting.removeFirst())
    }

    override fun onCancel(arguments: Any?) {
        sink = null
    }

    private companion object {
        const val MAX_WAITING = 120
    }
}
