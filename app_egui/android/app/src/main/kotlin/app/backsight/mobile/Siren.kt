package app.backsight.mobile

import android.media.AudioAttributes
import android.media.AudioDeviceInfo
import android.media.AudioFocusRequest
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioTrack
import android.content.Context
import kotlin.math.PI
import kotlin.math.sin

/** A looping two-way sweep on the alarm stream, from the phone's own speaker. */
class Siren(context: Context) {
    private val state = BacksightApp.from(context).state
    private val audio = context.getSystemService(AudioManager::class.java)
    private val attributes = AudioAttributes.Builder()
        .setUsage(AudioAttributes.USAGE_ALARM)
        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
        .build()
    private val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT)
        .setAudioAttributes(attributes)
        .setOnAudioFocusChangeListener { }
        .build()
    private var track: AudioTrack? = null

    fun start() {
        if (track != null) return
        raiseVolume()
        audio.requestAudioFocus(focus)
        track = build().apply { play() }
    }

    fun stop() {
        val playing = track ?: return
        track = null
        playing.pause()
        playing.release()
        audio.abandonAudioFocusRequest(focus)
        restoreVolume()
    }

    /** If the process died mid-siren the sound ended with it, but the volume stayed up. */
    fun restoreVolumeAfterCrash() = restoreVolume()

    private fun raiseVolume() {
        if (state.alarmVolume < 0) state.alarmVolume = audio.getStreamVolume(AudioManager.STREAM_ALARM)
        setVolume(audio.getStreamMaxVolume(AudioManager.STREAM_ALARM))
    }

    private fun restoreVolume() {
        val before = state.alarmVolume
        if (before < 0) return
        setVolume(before)
        state.alarmVolume = -1
    }

    // Do Not Disturb policies can refuse this. The siren then plays at the current volume.
    private fun setVolume(level: Int) {
        try {
            audio.setStreamVolume(AudioManager.STREAM_ALARM, level, 0)
        } catch (_: SecurityException) {
        }
    }

    private fun build(): AudioTrack {
        val samples = sweep()
        val format = AudioFormat.Builder()
            .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
            .setSampleRate(RATE)
            .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
            .build()
        return AudioTrack.Builder()
            .setAudioAttributes(attributes)
            .setAudioFormat(format)
            .setTransferMode(AudioTrack.MODE_STATIC)
            .setBufferSizeInBytes(samples.size * Short.SIZE_BYTES)
            .build()
            .apply {
                write(samples, 0, samples.size)
                setLoopPoints(0, samples.size, -1)
                val speaker = audio.getDevices(AudioManager.GET_DEVICES_OUTPUTS)
                    .firstOrNull { it.type == AudioDeviceInfo.TYPE_BUILTIN_SPEAKER }
                if (speaker != null) preferredDevice = speaker
            }
    }

    /** 1.8 to 3.2 kHz and back in half a second, where small speakers and ears are strongest. */
    private fun sweep(): ShortArray {
        val length = RATE / 2
        var phase = 0.0
        return ShortArray(length) { i ->
            val position = i.toDouble() / length
            val rise = if (position < 0.5) position * 2 else (1 - position) * 2
            phase += 2 * PI * (1800 + 1400 * rise) / RATE
            // Third harmonic for bite; the peak stays under full scale.
            val wave = 0.8 * sin(phase) + 0.18 * sin(3 * phase)
            (wave * Short.MAX_VALUE).toInt().toShort()
        }
    }

    private companion object {
        const val RATE = 44_100
    }
}
