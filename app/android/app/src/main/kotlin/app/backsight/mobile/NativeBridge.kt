package app.backsight.mobile

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.telephony.TelephonyManager
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.EventChannel
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import java.util.Locale
import java.util.concurrent.Executors

/** The contract in docs/CONTRACT.md. Every call and reply is on the main thread. */
class NativeBridge(
    private val app: BacksightApp,
    messenger: BinaryMessenger,
) : MethodChannel.MethodCallHandler {
    private val main = Handler(Looper.getMainLooper())
    private val vaultThread = Executors.newSingleThreadExecutor()
    private val vault = Vault(app)
    private val radios = Radios(app)
    private val wifiInfo = WifiInfoReader(app)
    private val locator = Locator(app)
    private var activity: MainActivity? = null
    val currentActivity get() = activity
    private var openedAlert: String? = null

    val permissions = Permissions(app)
    val authenticator = Authenticator(app)
    val exporter = Exporter(app)

    init {
        MethodChannel(messenger, "backsight/native").setMethodCallHandler(this)
        EventChannel(messenger, "backsight/events").setStreamHandler(app.events)
        radios.watch(::emitState)
    }

    fun attach(activity: MainActivity) {
        this.activity = activity
    }

    fun detach(activity: MainActivity) {
        if (this.activity !== activity) return
        this.activity = null
        permissions.onActivityGone()
        authenticator.onActivityGone()
    }

    fun onAlertOpened(id: String) {
        if (app.events.hasListener) app.events.emit("open", "id" to id) else openedAlert = id
    }

    fun emitState() {
        app.events.emit("state", "running" to ProtectionService.running, *radios.read().toList().toTypedArray())
    }

    override fun onMethodCall(call: MethodCall, result: MethodChannel.Result) {
        try {
            handle(call, result)
        } catch (_: ActivityNotFoundException) {
            result.error("unavailable", "No app on this phone can do that", null)
        } catch (e: IllegalArgumentException) {
            result.error("argument", e.message, null)
        }
    }

    private fun handle(call: MethodCall, result: MethodChannel.Result) {
        when (call.method) {
            "info" -> result.success(info())
            "permissions" -> result.success(permissions.read(activity))
            "requestPermissions" -> permissions.request(activity) { result.success(it) }
            "radios" -> result.success(radios.read())
            "openSettings" -> {
                open(settingsIntent(call.string("page")))
                result.success(null)
            }

            "start" -> start(result)
            "stop" -> {
                ProtectionService.stop()
                result.success(null)
            }
            "isRunning" -> result.success(ProtectionService.running)
            "setStatus" -> {
                app.notifications.setStatus(call.string("title"), call.string("body"), ProtectionService.running)
                result.success(null)
            }

            "alert" -> {
                app.notifications.alert(call.id(), call.string("title"), call.string("body"))
                result.success(null)
            }
            "cancelAlert" -> {
                app.notifications.cancelAlert(call.id())
                result.success(null)
            }
            "siren" -> {
                if (call.flag("on")) app.siren.start() else app.siren.stop()
                result.success(null)
            }

            "dial" -> {
                open(Intent(Intent.ACTION_DIAL, Uri.fromParts("tel", call.string("number"), null)))
                result.success(null)
            }
            "sms" -> {
                sms(call.argument<List<String>>("numbers").orEmpty(), call.string("body"))
                result.success(null)
            }
            "share" -> {
                share(call.string("subject"), call.string("text"))
                result.success(null)
            }

            "exportFile" -> {
                val bytes = requireNotNull(call.argument<ByteArray>("bytes")) { "bytes is missing" }
                exporter.export(activity, call.string("name"), bytes) { outcome ->
                    outcome.fold({ result.success(it) }, { result.error("unavailable", it.message, null) })
                }
            }

            "locate" -> locator.locate { result.success(it) }
            "wifiInfo" -> wifiInfo.read { result.success(it) }

            "loadVault" -> onVault(result) { vault.load() }
            "saveVault" -> {
                val bytes = requireNotNull(call.argument<ByteArray>("bytes")) { "bytes is missing" }
                onVault(result) { vault.save(bytes) }
            }
            "wipeVault" -> {
                app.notifications.cancelAllAlerts()
                onVault(result) { vault.wipe() }
            }

            "authenticate" -> authenticator.authenticate(activity, call.string("reason")) { result.success(it) }
            "canAuthenticate" -> result.success(authenticator.available)
            "secureScreen" -> {
                val on = call.flag("on")
                app.state.secureScreen = on
                activity?.setSecure(on)
                result.success(null)
            }
            "takeOpened" -> {
                result.success(openedAlert)
                openedAlert = null
            }

            else -> result.notImplemented()
        }
    }

    private fun info(): Map<String, Any> {
        val phone = app.getSystemService(TelephonyManager::class.java)
        val country = sequenceOf(phone?.networkCountryIso, phone?.simCountryIso, Locale.getDefault().country)
            .firstOrNull { it?.length == 2 }
            .orEmpty()
        return mapOf(
            "platform" to "android",
            "sdk" to Build.VERSION.SDK_INT,
            "version" to app.packageManager.getPackageInfo(app.packageName, 0).versionName.orEmpty(),
            "country" to country.uppercase(Locale.ROOT),
            "wifiScan" to true,
        )
    }

    private fun start(result: MethodChannel.Result) {
        val granted = permissions.read(activity)
        val missing = when {
            granted["location"] != Permissions.GRANTED -> "Allow precise location first"
            granted["nearby"] != Permissions.GRANTED -> "Allow nearby devices first"
            else -> null
        }
        if (missing != null) {
            result.success(mapOf("ok" to false, "error" to missing))
            return
        }
        ProtectionService.start(app) { error -> result.success(mapOf("ok" to (error == null), "error" to error)) }
    }

    private fun onVault(result: MethodChannel.Result, work: () -> Any?) {
        vaultThread.execute {
            val outcome = runCatching(work)
            main.post {
                outcome.fold(
                    { result.success(if (it is Unit) null else it) },
                    { result.error("vault", it.message ?: it.javaClass.simpleName, null) },
                )
            }
        }
    }

    private fun sms(numbers: List<String>, body: String) {
        require(numbers.isNotEmpty()) { "numbers is empty" }
        val to = numbers.joinToString(";") { Uri.encode(it) }
        open(Intent(Intent.ACTION_SENDTO, Uri.parse("smsto:$to")).putExtra("sms_body", body))
    }

    private fun share(subject: String, text: String) {
        val send = Intent(Intent.ACTION_SEND)
            .setType("text/plain")
            .putExtra(Intent.EXTRA_SUBJECT, subject)
            .putExtra(Intent.EXTRA_TEXT, text)
        open(Intent.createChooser(send, subject))
    }

    private fun settingsIntent(page: String) = when (page) {
        "app" -> Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", app.packageName, null))
        "bluetooth" -> Intent(Settings.ACTION_BLUETOOTH_SETTINGS)
        "location" -> Intent(Settings.ACTION_LOCATION_SOURCE_SETTINGS)
        "wifi" -> Intent(Settings.ACTION_WIFI_SETTINGS)
        "security" -> Intent(Settings.ACTION_SECURITY_SETTINGS)
        "battery" -> Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)
        else -> throw IllegalArgumentException("Unknown settings page")
    }

    private fun open(intent: Intent) {
        val from: Context = activity ?: app
        if (activity == null) intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        from.startActivity(intent)
    }

    private fun MethodCall.string(key: String) = requireNotNull(argument<String>(key)) { "$key is missing" }

    private fun MethodCall.flag(key: String) = requireNotNull(argument<Boolean>(key)) { "$key is missing" }

    private fun MethodCall.id() = string("id").also {
        require(it.length <= Notifications.MAX_ID_LENGTH) { "id is too long" }
    }
}
