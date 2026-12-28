package app.backsight.mobile

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.Settings
import android.telephony.TelephonyManager
import org.json.JSONArray
import org.json.JSONObject
import java.util.Locale
import java.util.concurrent.Executors

/** Carries out what the core asks for and sends back the answers. Main thread only. */
class NativeBridge(private val app: BacksightApp) {
    private val main = Handler(Looper.getMainLooper())
    private val vaultThread = Executors.newSingleThreadExecutor()
    private val vault = Vault(app)
    private val radios = Radios(app)
    private val wifiInfo = WifiInfoReader(app)
    private val locator = Locator(app)
    private var activity: MainActivity? = null
    val currentActivity get() = activity
    private var pumping = false

    val permissions = Permissions(app)
    val authenticator = Authenticator(app)
    val exporter = Exporter(app)

    private val ticker = object : Runnable {
        override fun run() {
            main.postDelayed(this, TICK_MS)
            Core.tick(SystemClock.elapsedRealtime())
            pump()
        }
    }

    fun begin() {
        val hello = mapOf(
            "version" to app.packageManager.getPackageInfo(app.packageName, 0).versionName.orEmpty(),
            "country" to country(),
            "permissions" to permissions.read(null),
            "running" to ProtectionService.running,
        ) + radios.read()
        Core.begin(JSONObject(hello).toString().toByteArray())
        radios.watch(::emitState)
        main.postDelayed(ticker, TICK_MS)
        pump()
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

    fun onAlertOpened(id: String) = app.events.emit("open", "id" to id)

    fun emitState() {
        app.events.emit("state", "running" to ProtectionService.running, *radios.read().toList().toTypedArray())
    }

    /** Carries out what is waiting, in order, and has the screen drawn again. */
    fun pump() {
        if (pumping) return
        pumping = true
        try {
            while (true) {
                val batch = JSONArray(String(Core.commands() ?: break))
                for (i in 0 until batch.length()) carryOut(batch.getJSONObject(i))
            }
        } finally {
            pumping = false
        }
        activity?.redraw()
    }

    private fun carryOut(command: JSONObject) {
        val reply = Reply(command.optInt("id"))
        try {
            handle(command, reply)
        } catch (e: RuntimeException) {
            // No app for it, or refused by the system. The number lets the screen say what to dial.
            reply.failed(command.optString("number"))
        }
    }

    /** Answers once. Commands without a number want no answer. */
    private inner class Reply(private val id: Int) {
        private var open = id != 0

        fun done(value: Any? = null) = send(true, encode(value))

        fun failed(why: String? = null) = send(false, encode(why))

        fun send(ok: Boolean, body: ByteArray?) {
            if (!open) return
            open = false
            Core.reply(id, ok, body)
            pump()
        }

        private fun encode(value: Any?): ByteArray = when (value) {
            null -> "null"
            is String -> JSONObject.quote(value)
            is Map<*, *> -> JSONObject(value).toString()
            else -> value.toString()
        }.toByteArray()
    }

    private fun handle(command: JSONObject, reply: Reply) {
        when (val what = command.getString("do")) {
            "permissions" -> reply.done(permissions.read(activity))
            "requestPermissions" -> permissions.request(activity) { reply.done(it) }
            "openSettings" -> open(settingsIntent(command.getString("page")))

            "start" -> start(reply)
            "stop" -> ProtectionService.stop()
            "setStatus" -> app.notifications.setStatus(
                command.getString("title"),
                command.getString("body"),
                ProtectionService.running,
            )

            "alert" -> app.notifications.alert(
                command.getString("alert"),
                command.getString("title"),
                command.getString("body"),
            )
            "cancelAlert" -> app.notifications.cancelAlert(command.getString("alert"))
            "siren" -> if (command.getBoolean("on")) app.siren.start() else app.siren.stop()

            "dial" -> {
                open(Intent(Intent.ACTION_DIAL, Uri.fromParts("tel", command.getString("number"), null)))
                reply.done()
            }
            "sms" -> {
                val numbers = command.getJSONArray("numbers")
                sms(List(numbers.length(), numbers::getString), command.getString("body"))
                reply.done()
            }
            "share" -> {
                share(command.getString("subject"), command.getString("text"))
                reply.done()
            }
            "exportFile" -> exporter.export(activity, command.getString("name"), blob(command)) { outcome ->
                outcome.fold({ reply.done(it) }, { reply.failed(it.message) })
            }

            "locate" -> locator.locate { reply.done(it) }
            "wifiInfo" -> wifiInfo.read { reply.done(it) }

            "loadVault" -> onVault(reply) { vault.load() }
            "saveVault" -> {
                val bytes = blob(command)
                onVault(reply) {
                    vault.save(bytes)
                    null
                }
            }
            "wipeVault" -> {
                app.notifications.cancelAllAlerts()
                onVault(reply) {
                    vault.wipe()
                    null
                }
            }

            "authenticate" -> authenticator.authenticate(activity, command.getString("reason")) { reply.done(it) }
            "canAuthenticate" -> reply.done(authenticator.available)
            "secureScreen" -> {
                val on = command.getBoolean("on")
                app.state.secureScreen = on
                activity?.setSecure(on)
            }
            "keyboard" -> activity?.keyboard(command)

            else -> error("Unknown command $what")
        }
    }

    private fun blob(command: JSONObject) = checkNotNull(Core.blob(command.getInt("id"))) { "No bytes" }

    private fun country(): String {
        val phone = app.getSystemService(TelephonyManager::class.java)
        return sequenceOf(phone?.networkCountryIso, phone?.simCountryIso, Locale.getDefault().country)
            .firstOrNull { it?.length == 2 }
            .orEmpty()
            .uppercase(Locale.ROOT)
    }

    private fun start(reply: Reply) {
        val granted = permissions.read(activity)
        val missing = when {
            granted["location"] != Permissions.GRANTED -> "Allow precise location first"
            granted["nearby"] != Permissions.GRANTED -> "Allow nearby devices first"
            else -> null
        }
        if (missing != null) {
            reply.done(mapOf("error" to missing))
            return
        }
        ProtectionService.start(app) { error -> reply.done(mapOf("error" to error)) }
    }

    /** One thread, so a wipe always comes after the saves asked for before it. */
    private fun onVault(reply: Reply, work: () -> ByteArray?) {
        vaultThread.execute {
            val outcome = runCatching(work)
            main.post { reply.send(outcome.isSuccess, outcome.getOrNull()) }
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

    private companion object {
        const val TICK_MS = 15_000L
    }
}
