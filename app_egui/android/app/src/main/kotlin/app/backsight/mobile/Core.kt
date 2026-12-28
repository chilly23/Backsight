package app.backsight.mobile

/**
 * The Rust side: detection, records and everything drawn. Text goes across as UTF-8 bytes.
 * Main thread only, except where noted. Rust never calls back; it queues commands for [NativeBridge].
 */
object Core {
    init {
        System.loadLibrary("backsight")
    }

    external fun begin(hello: ByteArray)

    external fun event(json: ByteArray)

    external fun reply(id: Int, ok: Boolean, body: ByteArray?)

    /** Every 15 seconds. [at] is time since boot, standby included. */
    external fun tick(at: Long)

    external fun visible(on: Boolean, at: Long)

    /** False if there is nothing to go back from. */
    external fun back(): Boolean

    /** A JSON list, or null if nothing is waiting. */
    external fun commands(): ByteArray?

    /** The bytes that belong to a command. */
    external fun blob(id: Int): ByteArray?

    /** Bars are left, top, right, bottom in pixels. */
    external fun screen(density: Float, scales: FloatArray, bars: IntArray, keyboard: Int, dark: Boolean, still: Boolean)

    external fun touch(phase: Int, x: Float, y: Float)

    /** Positions count code points. */
    external fun typed(text: ByteArray, start: Int, end: Int)

    /** GL thread. The graphics context is new and empty. */
    external fun surface()

    /** GL thread. Milliseconds until the next frame is due, or -1; plus [WAITING] if commands wait. */
    external fun frame(width: Int, height: Int): Long

    const val WAITING = 1L shl 40
}
