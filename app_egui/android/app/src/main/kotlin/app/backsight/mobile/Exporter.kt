package app.backsight.mobile

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.os.Handler
import android.os.Looper
import kotlin.concurrent.thread

/** Saves a file where the user chooses. The system picker grants access to that one file only. */
class Exporter(private val app: BacksightApp) {
    private class Pending(val bytes: ByteArray, val done: (Result<Boolean>) -> Unit)

    private val main = Handler(Looper.getMainLooper())
    private var pending: Pending? = null

    fun export(activity: MainActivity?, name: String, bytes: ByteArray, done: (Result<Boolean>) -> Unit) {
        cancel()
        if (activity == null) {
            done(Result.failure(IllegalStateException("Open Backsight to export")))
            return
        }
        val pick = Intent(Intent.ACTION_CREATE_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE)
            .setType("application/json")
            .putExtra(Intent.EXTRA_TITLE, name)
        pending = Pending(bytes, done)
        try {
            @Suppress("DEPRECATION")
            activity.startActivityForResult(pick, REQUEST)
        } catch (e: ActivityNotFoundException) {
            pending = null
            throw e
        }
    }

    fun onActivityResult(requestCode: Int, resultCode: Int, target: Uri?) {
        if (requestCode != REQUEST) return
        val current = pending ?: return
        pending = null
        if (resultCode != Activity.RESULT_OK || target == null) {
            current.done(Result.success(false))
            return
        }
        thread(name = "export") {
            val outcome = runCatching {
                val stream = checkNotNull(app.contentResolver.openOutputStream(target, "wt")) { "The file could not be opened" }
                stream.use { it.write(current.bytes) }
                true
            }
            main.post { current.done(outcome) }
        }
    }

    fun cancel() {
        val current = pending ?: return
        pending = null
        current.done(Result.success(false))
    }

    private companion object {
        const val REQUEST = 43
    }
}
