package app.backsight.mobile

import android.app.Activity
import android.app.KeyguardManager
import android.content.Context
import android.hardware.biometrics.BiometricManager.Authenticators
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.CancellationSignal
import androidx.annotation.RequiresApi

/** Fingerprint, face or screen lock, through the system's own screens. */
class Authenticator(context: Context) {
    private val keyguard = context.getSystemService(KeyguardManager::class.java)
    private var pending: ((Boolean) -> Unit)? = null
    private var cancel: CancellationSignal? = null

    val available get() = keyguard.isDeviceSecure

    fun authenticate(activity: Activity?, reason: String, done: (Boolean) -> Unit) {
        cancel?.cancel()
        finish(false)
        if (activity == null || !available) {
            done(false)
            return
        }
        pending = done
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) prompt(activity, reason) else confirm(activity, reason)
    }

    fun onActivityResult(requestCode: Int, resultCode: Int) {
        if (requestCode == REQUEST) finish(resultCode == Activity.RESULT_OK)
    }

    fun onActivityGone() {
        cancel?.cancel()
        finish(false)
    }

    @RequiresApi(Build.VERSION_CODES.Q)
    private fun prompt(activity: Activity, reason: String) {
        val builder = BiometricPrompt.Builder(activity)
            .setTitle(activity.getString(R.string.unlock_title))
            .setDescription(reason)
            .setConfirmationRequired(false)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            builder.setAllowedAuthenticators(Authenticators.BIOMETRIC_STRONG or Authenticators.DEVICE_CREDENTIAL)
        } else {
            @Suppress("DEPRECATION")
            builder.setDeviceCredentialAllowed(true)
        }
        val signal = CancellationSignal()
        cancel = signal
        val callback = object : BiometricPrompt.AuthenticationCallback() {
            override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) = end(true)

            override fun onAuthenticationError(errorCode: Int, message: CharSequence) = end(false)

            // A cancelled prompt may report back after a newer one has started.
            private fun end(ok: Boolean) {
                if (cancel === signal) finish(ok)
            }
        }
        builder.build().authenticate(signal, activity.mainExecutor, callback)
    }

    @Suppress("DEPRECATION")
    private fun confirm(activity: Activity, reason: String) {
        val intent = keyguard.createConfirmDeviceCredentialIntent(activity.getString(R.string.unlock_title), reason)
        if (intent == null) finish(false) else activity.startActivityForResult(intent, REQUEST)
    }

    private fun finish(ok: Boolean) {
        cancel = null
        val done = pending ?: return
        pending = null
        done(ok)
    }

    private companion object {
        const val REQUEST = 71
    }
}
