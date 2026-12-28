package app.backsight.mobile

import android.content.Context

/** Small flags that must survive the process. Nothing personal belongs here. */
class SavedState(context: Context) {
    private val prefs = context.getSharedPreferences("state", Context.MODE_PRIVATE)

    /** Protection is meant to be on. Lets the boot receiver know that it was interrupted. */
    var protectionOn: Boolean
        get() = prefs.getBoolean("on", false)
        set(value) = prefs.edit().putBoolean("on", value).apply()

    /** Applied before the core is up, so the first frame of a new activity is already covered. */
    var secureScreen: Boolean
        get() = prefs.getBoolean("secure", false)
        set(value) = prefs.edit().putBoolean("secure", value).apply()

    /** Alarm volume to put back, or -1. Written at once because the process may die mid-siren. */
    var alarmVolume: Int
        get() = prefs.getInt("alarmVolume", -1)
        set(value) {
            prefs.edit().putInt("alarmVolume", value).commit()
        }

    fun isBlocked(group: String) = prefs.getBoolean("blocked.$group", false)

    fun setBlocked(group: String, value: Boolean) = prefs.edit().putBoolean("blocked.$group", value).apply()
}
