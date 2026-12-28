package app.backsight.mobile

import android.annotation.SuppressLint
import android.opengl.GLSurfaceView
import android.os.Build
import android.provider.Settings
import android.text.Editable
import android.text.InputFilter
import android.text.InputType
import android.text.Selection
import android.util.TypedValue
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.WindowInsets
import android.view.inputmethod.BaseInputConnection
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputMethodManager
import org.json.JSONObject
import javax.microedition.khronos.egl.EGLConfig
import javax.microedition.khronos.opengles.GL10

/** The one view. Everything in it is drawn by the core, and only when something changed. */
class Screen(private val activity: MainActivity) : GLSurfaceView(activity), GLSurfaceView.Renderer {
    private val app = BacksightApp.from(activity)
    private val input = activity.getSystemService(InputMethodManager::class.java)
    private val redraw = Runnable(::requestRender)
    private val pump = Runnable { app.bridge.pump() }
    private var surfaceWidth = 1
    private var surfaceHeight = 1
    private var bars = IntArray(4)
    private var keyboardHeight = 0

    init {
        setEGLContextClientVersion(3)
        setEGLConfigChooser(8, 8, 8, 0, 0, 0)
        preserveEGLContextOnPause = true
        // Nothing lies over it, and this way there is no black hole before the first frame.
        setZOrderOnTop(true)
        isFocusable = true
        isFocusableInTouchMode = true
        setRenderer(this)
        renderMode = RENDERMODE_WHEN_DIRTY
        setOnApplyWindowInsetsListener { _, insets ->
            read(insets)
            insets
        }
        describe()
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        requestApplyInsets()
    }

    override fun onDetachedFromWindow() {
        removeCallbacks(redraw)
        super.onDetachedFromWindow()
    }

    private fun read(insets: WindowInsets) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val b = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
            bars = intArrayOf(b.left, b.top, b.right, b.bottom)
            keyboardHeight = insets.getInsets(WindowInsets.Type.ime()).bottom
        } else {
            @Suppress("DEPRECATION")
            with(insets) {
                bars = intArrayOf(stableInsetLeft, systemWindowInsetTop, stableInsetRight, stableInsetBottom)
                keyboardHeight = if (systemWindowInsetBottom > stableInsetBottom) systemWindowInsetBottom else 0
            }
        }
        describe()
    }

    /** Tells the core how the phone is set up: density, text size, bars, dark mode, animations. */
    fun describe() {
        val metrics = resources.displayMetrics
        val scales = SIZES.map {
            TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, it, metrics) / metrics.density / it
        }
        val still = Settings.Global.getFloat(activity.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f
        val dark = MainActivity.isDark(resources.configuration)
        Core.screen(metrics.density, scales.toFloatArray(), bars, keyboardHeight, dark, still)
        requestRender()
    }

    // Drawing, on a thread of its own

    override fun onSurfaceCreated(gl: GL10?, config: EGLConfig?) = Core.surface()

    override fun onSurfaceChanged(gl: GL10?, width: Int, height: Int) {
        surfaceWidth = width
        surfaceHeight = height
    }

    override fun onDrawFrame(gl: GL10?) {
        val next = Core.frame(surfaceWidth, surfaceHeight)
        val waiting = next >= Core.WAITING - 1
        val delay = if (waiting) next - Core.WAITING else next
        if (waiting) post(pump)
        removeCallbacks(redraw)
        if (delay == 0L) requestRender() else if (delay > 0) postDelayed(redraw, delay)
    }

    // Touch

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        val phase = when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> DOWN
            MotionEvent.ACTION_MOVE -> MOVE
            MotionEvent.ACTION_UP -> UP
            // A second finger ends what the first one was doing.
            MotionEvent.ACTION_POINTER_DOWN, MotionEvent.ACTION_CANCEL -> CANCEL
            else -> return true
        }
        Core.touch(phase, event.x, event.y)
        requestRender()
        return true
    }

    // Typing. The keyboard edits this copy, and the core is told the result.

    private var typing = false
    private var phone = false
    private val draft: Editable = Editable.Factory.getInstance().newEditable("").apply {
        filters = arrayOf(
            InputFilter.LengthFilter(MAX_TEXT),
            InputFilter { source, start, end, _, _, _ ->
                val part = source.subSequence(start, end).toString()
                if ('\n' in part) part.replace('\n', ' ') else null
            },
        )
    }

    fun keyboard(command: JSONObject) {
        if (!command.getBoolean("show")) {
            typing = false
            input.hideSoftInputFromWindow(windowToken, 0)
            input.restartInput(this)
            return
        }
        // Later on only the caret counts: the draft may already be a letter ahead.
        val fresh = command.getBoolean("fresh")
        if (fresh) {
            draft.replace(0, draft.length, command.getString("text"))
            phone = command.getBoolean("phone")
        }
        Selection.setSelection(
            draft,
            command.getInt("start").coerceAtMost(draft.length),
            command.getInt("end").coerceAtMost(draft.length),
        )
        requestFocus()
        if (fresh || !typing) {
            typing = true
            input.restartInput(this)
        } else {
            tellKeyboard()
        }
        input.showSoftInput(this, 0)
    }

    private fun tellKeyboard() = input.updateSelection(
        this,
        Selection.getSelectionStart(draft),
        Selection.getSelectionEnd(draft),
        BaseInputConnection.getComposingSpanStart(draft),
        BaseInputConnection.getComposingSpanEnd(draft),
    )

    private fun edited() {
        if (!typing) return
        tellKeyboard()
        val text = draft.toString()
        val start = Selection.getSelectionStart(draft).coerceIn(0, text.length)
        val end = Selection.getSelectionEnd(draft).coerceIn(0, text.length)
        Core.typed(text.toByteArray(), text.codePointCount(0, start), text.codePointCount(0, end))
        requestRender()
    }

    override fun onCheckIsTextEditor() = typing

    override fun onCreateInputConnection(info: EditorInfo): InputConnection? {
        if (!typing) return null
        info.inputType = if (phone) {
            InputType.TYPE_CLASS_PHONE
        } else {
            InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_WORDS
        }
        // Names of people and places: the keyboard should not learn them.
        info.imeOptions = EditorInfo.IME_ACTION_DONE or EditorInfo.IME_FLAG_NO_EXTRACT_UI or
            EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING
        info.initialSelStart = Selection.getSelectionStart(draft)
        info.initialSelEnd = Selection.getSelectionEnd(draft)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) info.setInitialSurroundingText(draft)
        return Draft()
    }

    private inner class Draft : BaseInputConnection(this@Screen, true) {
        private var depth = 0

        override fun getEditable() = draft

        override fun beginBatchEdit(): Boolean {
            depth++
            return true
        }

        override fun endBatchEdit(): Boolean {
            if (depth > 0) depth--
            if (depth == 0) edited()
            return depth > 0
        }

        private fun after(done: Boolean): Boolean {
            if (depth == 0) edited()
            return done
        }

        override fun commitText(text: CharSequence?, position: Int) = after(super.commitText(text, position))

        override fun setComposingText(text: CharSequence?, position: Int) =
            after(super.setComposingText(text, position))

        override fun setComposingRegion(start: Int, end: Int) = after(super.setComposingRegion(start, end))

        override fun finishComposingText() = after(super.finishComposingText())

        override fun deleteSurroundingText(before: Int, after: Int) =
            after(super.deleteSurroundingText(before, after))

        override fun deleteSurroundingTextInCodePoints(before: Int, after: Int) =
            after(super.deleteSurroundingTextInCodePoints(before, after))

        override fun setSelection(start: Int, end: Int) = after(super.setSelection(start, end))

        override fun performEditorAction(action: Int): Boolean {
            input.hideSoftInputFromWindow(windowToken, 0)
            return true
        }
    }

    /** Backspace from some keyboards, and everything from one that is plugged in. */
    override fun onKeyDown(code: Int, event: KeyEvent): Boolean {
        if (!typing) return super.onKeyDown(code, event)
        val a = Selection.getSelectionStart(draft).coerceAtLeast(0)
        val b = Selection.getSelectionEnd(draft).coerceAtLeast(0)
        val (start, end) = minOf(a, b) to maxOf(a, b)
        when {
            code == KeyEvent.KEYCODE_DEL && end > start -> draft.delete(start, end)
            code == KeyEvent.KEYCODE_DEL && start > 0 ->
                draft.delete(Character.offsetByCodePoints(draft, start, -1), start)
            code == KeyEvent.KEYCODE_DEL -> Unit
            code == KeyEvent.KEYCODE_ENTER -> input.hideSoftInputFromWindow(windowToken, 0)
            event.unicodeChar != 0 && !event.isCtrlPressed ->
                draft.replace(start, end, String(Character.toChars(event.unicodeChar)))
            else -> return super.onKeyDown(code, event)
        }
        edited()
        return true
    }

    private companion object {
        const val DOWN = 0
        const val MOVE = 1
        const val UP = 2
        const val CANCEL = 3
        const val MAX_TEXT = 40

        /** The text sizes in use. The same order as in the core. */
        val SIZES = listOf(38f, 28f, 20f, 17f, 16f)
    }
}
