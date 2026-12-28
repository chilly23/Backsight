package app.backsight.mobile

import android.annotation.SuppressLint
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothManager
import android.bluetooth.le.BluetoothLeScanner
import android.bluetooth.le.ScanCallback
import android.bluetooth.le.ScanFilter
import android.bluetooth.le.ScanResult
import android.bluetooth.le.ScanSettings
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.ParcelUuid
import android.os.PowerManager
import android.os.SystemClock
import java.util.UUID

/**
 * Listens to Bluetooth LE advertisements and never connects to anything.
 *
 * Android pauses unfiltered scans while the screen is off, so a broad filter list takes over then.
 * Scans are renewed well inside the limit after which Android quietly downgrades them, and starts
 * are spaced to stay under five in thirty seconds, past which Android ignores them.
 */
@SuppressLint("MissingPermission") // ProtectionService checks the permission before it starts this.
class BleScanner(private val context: Context, private val events: Events) {
    private class Seen(val rssi: Int, val fields: Map<String, Any?>, val bytes: ByteArray?)

    private val handler = Handler(Looper.getMainLooper())
    private val adapter = context.getSystemService(BluetoothManager::class.java)?.adapter
    private val power = context.getSystemService(PowerManager::class.java)
    private val batch = HashMap<String, Seen>()
    private val starts = ArrayDeque<Long>()
    private var active: BluetoothLeScanner? = null

    private val restart = Runnable { restart() }
    private val flush = object : Runnable {
        override fun run() {
            flush()
            handler.postDelayed(this, BATCH_MS)
        }
    }

    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            when (intent.action) {
                Intent.ACTION_SCREEN_OFF -> restartIn(0)
                Intent.ACTION_SCREEN_ON -> restartIn(SCREEN_ON_DELAY_MS)
                BluetoothAdapter.ACTION_STATE_CHANGED ->
                    when (intent.getIntExtra(BluetoothAdapter.EXTRA_STATE, BluetoothAdapter.ERROR)) {
                        BluetoothAdapter.STATE_ON -> restartIn(ADAPTER_ON_DELAY_MS)
                        BluetoothAdapter.STATE_TURNING_OFF, BluetoothAdapter.STATE_OFF -> active = null
                    }
            }
        }
    }

    private val callback = object : ScanCallback() {
        override fun onScanResult(callbackType: Int, result: ScanResult) = add(result)

        override fun onBatchScanResults(results: List<ScanResult>) = results.forEach(::add)

        override fun onScanFailed(errorCode: Int) {
            if (errorCode == SCAN_FAILED_ALREADY_STARTED) return
            active = null
            restartIn(RETRY_MS)
        }
    }

    fun start() {
        val filter = IntentFilter(BluetoothAdapter.ACTION_STATE_CHANGED).apply {
            addAction(Intent.ACTION_SCREEN_OFF)
            addAction(Intent.ACTION_SCREEN_ON)
        }
        context.registerReceiver(receiver, filter)
        handler.postDelayed(flush, BATCH_MS)
        restart()
    }

    fun stop() {
        context.unregisterReceiver(receiver)
        handler.removeCallbacksAndMessages(null)
        stopScan()
        flush()
    }

    private fun restartIn(delay: Long) {
        handler.removeCallbacks(restart)
        handler.postDelayed(restart, delay)
    }

    private fun restart() {
        handler.removeCallbacks(restart)
        val now = SystemClock.elapsedRealtime()
        while (starts.isNotEmpty() && now - starts.first() > START_WINDOW_MS) starts.removeFirst()
        if (starts.size >= MAX_STARTS) {
            // The scan that is running, if any, carries on until the next start is allowed.
            handler.postDelayed(restart, START_WINDOW_MS - (now - starts.first()) + 100)
            return
        }
        stopScan()
        val scanner = adapter?.takeIf { it.isEnabled }?.bluetoothLeScanner
        if (scanner == null) {
            handler.postDelayed(restart, RETRY_MS)
            return
        }
        val settings = ScanSettings.Builder()
            .setScanMode(ScanSettings.SCAN_MODE_BALANCED)
            .setCallbackType(ScanSettings.CALLBACK_TYPE_ALL_MATCHES)
            .build()
        starts.addLast(now)
        try {
            scanner.startScan(if (power.isInteractive) null else screenOffFilters, settings, callback)
            active = scanner
            handler.postDelayed(restart, RENEW_MS)
        } catch (_: IllegalStateException) {
            // The adapter went off in between.
            handler.postDelayed(restart, RETRY_MS)
        }
    }

    private fun stopScan() {
        val scanner = active ?: return
        active = null
        try {
            scanner.stopScan(callback)
        } catch (_: IllegalStateException) {
        } catch (_: SecurityException) {
        }
    }

    private fun add(result: ScanResult) {
        val id = result.device.address ?: return
        val known = batch[id]
        if (known == null && batch.size >= MAX_PER_BATCH) return
        val bytes = result.scanRecord?.bytes
        // Most packets repeat the one before. Decoding each would keep the processor busy all day.
        if (known?.bytes != null && bytes != null && bytes.contentEquals(known.bytes)) {
            if (result.rssi > known.rssi) {
                batch[id] = Seen(result.rssi, known.fields + ("rssi" to result.rssi), bytes)
            }
            return
        }
        val fields = describe(id, result)
        batch[id] = when {
            known == null -> Seen(result.rssi, fields, bytes)
            result.rssi > known.rssi -> Seen(result.rssi, fill(fields, known.fields), bytes)
            else -> Seen(known.rssi, fill(known.fields, fields), bytes)
        }
    }

    /** Devices rotate through several advertisements; keep the strongest and fill its gaps. */
    private fun fill(main: Map<String, Any?>, other: Map<String, Any?>): Map<String, Any?> = main.mapValues { (key, value) ->
        when {
            // Company and payload belong together.
            key == "company" || key == "mfr" -> if (main["company"] == null) other[key] else value
            key == "services" -> (value as List<*> + other[key] as List<*>).distinct()
            key == "serviceData" -> other[key] as Map<*, *> + value as Map<*, *>
            else -> value ?: other[key]
        }
    }

    private fun flush() {
        if (batch.isEmpty()) return
        val items = batch.values.map { it.fields }
        batch.clear()
        events.emit("ble", "t" to System.currentTimeMillis(), "items" to items)
    }

    private fun describe(id: String, result: ScanResult): Map<String, Any?> {
        val record = result.scanRecord
        val maker = record?.manufacturerSpecificData?.takeIf { it.size() > 0 }
        return mapOf(
            "id" to id,
            "name" to record?.deviceName?.let(::cleanName),
            "rssi" to result.rssi,
            "company" to maker?.keyAt(0),
            "mfr" to maker?.valueAt(0)?.hex(),
            "services" to record?.serviceUuids.orEmpty().map { it.uuid.short() },
            "serviceData" to record?.serviceData.orEmpty().entries.associate { (uuid, data) ->
                uuid.uuid.short() to data?.hex().orEmpty()
            },
            "addrType" to addressType(result.device),
            "connectable" to result.isConnectable,
            "tx" to record?.txPowerLevel?.takeIf { it != Int.MIN_VALUE },
        )
    }

    private fun addressType(device: BluetoothDevice): String {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.VANILLA_ICE_CREAM) return "unknown"
        return when (device.addressType) {
            BluetoothDevice.ADDRESS_TYPE_PUBLIC -> "public"
            BluetoothDevice.ADDRESS_TYPE_RANDOM -> when (device.address.take(2).toInt(16) shr 6) {
                0b11 -> "static"
                0b01 -> "resolvable"
                0b00 -> "nonresolvable"
                else -> "unknown"
            }
            else -> "unknown"
        }
    }

    // Names are chosen by strangers: drop control and direction-changing characters.
    private fun cleanName(name: String) = name
        .filterNot { it.isISOControl() || it.category == CharCategory.FORMAT }
        .trim()
        .take(MAX_NAME)
        .ifEmpty { null }

    private fun ByteArray.hex(): String {
        val out = CharArray(size * 2)
        forEachIndexed { i, byte ->
            val value = byte.toInt() and 0xff
            out[i * 2] = DIGITS[value ushr 4]
            out[i * 2 + 1] = DIGITS[value and 15]
        }
        return String(out)
    }

    private fun UUID.short(): String {
        val full = toString()
        return if (full.startsWith("0000") && full.endsWith(BASE_UUID)) full.substring(4, 8) else full
    }

    private companion object {
        const val DIGITS = "0123456789abcdef"
        const val BATCH_MS = 2_000L
        const val RENEW_MS = 8 * 60_000L
        const val RETRY_MS = 15_000L
        const val SCREEN_ON_DELAY_MS = 3_000L
        const val ADAPTER_ON_DELAY_MS = 1_000L
        const val START_WINDOW_MS = 31_000L
        const val MAX_STARTS = 4
        const val MAX_PER_BATCH = 1_000
        const val MAX_NAME = 64
        const val BASE_UUID = "-0000-1000-8000-00805f9b34fb"

        /** Phone and tracker makers, by Bluetooth SIG company id. */
        val MAKERS = intArrayOf(
            0x004C, // Apple
            0x0075, // Samsung
            0x00E0, // Google
            0x0006, // Microsoft
            0x0008, // Motorola
            0x00C4, // LG
            0x012D, // Sony
            0x027D, // Huawei
            0x038F, // Xiaomi
            0x072F, // OnePlus
            0x079A, // Oppo
            0x0837, // vivo
            0x067C, // Tile
            0x0087, // Garmin
            0x01AB, // Meta
        )

        val SERVICES = listOf(
            "fd5a", // Samsung SmartTag
            "fd59", // Samsung SmartTag, not set up
            "feed", // Tile
            "feec", // Tile
            "feaa", // Google Find Hub
            "fcb2", // Unwanted tracker standard
            "fe2c", // Google Fast Pair
            "fef3", // Google Nearby
            "fcf1", // Google
            "fd6f", // Exposure notification
            "fe9f", // Google
            "fe33", // Chipolo
        )

        val screenOffFilters: List<ScanFilter> by lazy {
            val none = ByteArray(0)
            MAKERS.map { ScanFilter.Builder().setManufacturerData(it, none).build() } +
                SERVICES.flatMap {
                    val uuid = ParcelUuid.fromString("0000$it$BASE_UUID")
                    listOf(
                        ScanFilter.Builder().setServiceData(uuid, none).build(),
                        ScanFilter.Builder().setServiceUuid(uuid).build(),
                    )
                }
        }
    }
}
