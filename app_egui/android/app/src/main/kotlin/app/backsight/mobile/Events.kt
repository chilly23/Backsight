package app.backsight.mobile

import org.json.JSONObject

/** What the radios and the service report, on its way to the core. Main thread only. */
class Events(private val app: BacksightApp) {
    fun emit(type: String, vararg fields: Pair<String, Any?>) {
        Core.event(JSONObject(mapOf("type" to type, *fields)).toString().toByteArray())
        app.bridge.pump()
    }
}
