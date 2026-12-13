package com.swipeglide

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.TypedValue
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.WindowInsets

/**
 * Клавиатура, нарисованная на Canvas. Умеет мультитач, повтор Backspace,
 * Shift (однократный / Caps) и переключение букв/символов.
 *
 * Задел под glide-ввод: в обработчике ACTION_MOVE палец, ушедший с клавиши,
 * сейчас просто отменяет нажатие. Именно здесь позже собирается траектория жеста.
 */
class KeyboardView(context: Context) : View(context) {

    interface Listener {
        fun onText(text: String)
        fun onBackspace()
        fun onSpace()
        fun onEnter()
    }

    private enum class ShiftState { OFF, ONCE, CAPS }

    private class KeyRect(val key: Key, val rect: RectF, val hit: RectF)

    var listener: Listener? = null

    private var symbols = false
    private var shift = ShiftState.OFF
    private var enterLabel = "⏎"

    private val density = resources.displayMetrics.density
    private val rowHeight = 52f * density
    private val gap = 3f * density
    private val corner = 6f * density
    private val vPad = 4f * density
    private val bigText = sp(20f)
    private val smallText = sp(14f)

    // Высота системной навигационной панели: на Android 15+ окно клавиатуры
    // рисуется под ней, поэтому снизу нужен отступ.
    private var bottomInset = 0

    init {
        setOnApplyWindowInsetsListener { _, insets ->
            val b = if (Build.VERSION.SDK_INT >= 30) {
                insets.getInsets(WindowInsets.Type.navigationBars()).bottom
            } else {
                0
            }
            if (b != bottomInset) {
                bottomInset = b
                requestLayout()
            }
            insets
        }
    }

    private val keyRects = ArrayList<KeyRect>()
    private val pressed = HashMap<Int, KeyRect>()

    private val uiHandler = Handler(Looper.getMainLooper())
    private var repeatPointerId = -1
    private val repeatRunnable = object : Runnable {
        override fun run() {
            listener?.onBackspace()
            uiHandler.postDelayed(this, REPEAT_INTERVAL_MS)
        }
    }

    private val bgPaint = Paint().apply { color = COLOR_BG }
    private val keyPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val textPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = COLOR_TEXT
        textAlign = Paint.Align.CENTER
    }

    private fun sp(value: Float): Float =
        TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, value, resources.displayMetrics)

    /** Сброс при начале ввода в новом поле. */
    fun reset() {
        stopRepeat()
        pressed.clear()
        symbols = false
        shift = ShiftState.OFF
        rebuildRects()
        invalidate()
    }

    fun updateEnterLabel(label: String) {
        enterLabel = label
        invalidate()
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val w = getDefaultSize(suggestedMinimumWidth, widthMeasureSpec)
        val h = (rowHeight * KeyboardLayouts.letters.size + vPad * 2 + bottomInset).toInt()
        setMeasuredDimension(w, h)
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        requestApplyInsets()
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        rebuildRects()
    }

    override fun onDetachedFromWindow() {
        stopRepeat()
        super.onDetachedFromWindow()
    }

    private fun rebuildRects() {
        keyRects.clear()
        if (width == 0) return
        val rows = if (symbols) KeyboardLayouts.symbols else KeyboardLayouts.letters
        for ((r, row) in rows.withIndex()) {
            var total = 0f
            for (key in row) total += key.weight
            val unit = width.toFloat() / total
            val top = vPad + r * rowHeight
            var x = 0f
            for (key in row) {
                val w = unit * key.weight
                if (key.kind != KeyKind.SPACER) {
                    val hit = RectF(x, top, x + w, top + rowHeight)
                    val rect = RectF(
                        x + gap / 2, top + gap / 2,
                        x + w - gap / 2, top + rowHeight - gap / 2,
                    )
                    keyRects.add(KeyRect(key, rect, hit))
                }
                x += w
            }
        }
    }

    private fun labelFor(key: Key): String = when (key.kind) {
        KeyKind.CHAR ->
            if (shift != ShiftState.OFF && !symbols) key.label.uppercase() else key.label
        KeyKind.ENTER -> enterLabel
        KeyKind.SPACE -> "SwipeGlide"
        KeyKind.SHIFT -> if (shift == ShiftState.CAPS) "⇪" else "⇧"
        else -> key.label
    }

    override fun onDraw(canvas: Canvas) {
        canvas.drawRect(0f, 0f, width.toFloat(), height.toFloat(), bgPaint)
        for (kr in keyRects) {
            val isPressed = pressed.values.contains(kr)
            keyPaint.color = when {
                isPressed -> COLOR_KEY_PRESSED
                kr.key.kind == KeyKind.SHIFT && shift != ShiftState.OFF -> COLOR_KEY_ACCENT
                kr.key.kind == KeyKind.CHAR || kr.key.kind == KeyKind.SPACE -> COLOR_KEY
                else -> COLOR_KEY_SPECIAL
            }
            canvas.drawRoundRect(kr.rect, corner, corner, keyPaint)

            val label = labelFor(kr.key)
            textPaint.textSize = if (label.length > 1) smallText else bigText
            val baseline = kr.rect.centerY() - (textPaint.descent() + textPaint.ascent()) / 2
            canvas.drawText(label, kr.rect.centerX(), baseline, textPaint)
        }
    }

    private fun keyAt(x: Float, y: Float): KeyRect? = keyRects.firstOrNull { it.hit.contains(x, y) }

    override fun onTouchEvent(e: MotionEvent): Boolean {
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                val i = e.actionIndex
                val kr = keyAt(e.getX(i), e.getY(i))
                if (kr != null) {
                    val id = e.getPointerId(i)
                    pressed[id] = kr
                    onKeyDown(kr, id)
                    invalidate()
                }
            }
            MotionEvent.ACTION_MOVE -> {
                for (i in 0 until e.pointerCount) {
                    val id = e.getPointerId(i)
                    val kr = pressed[id] ?: continue
                    // Здесь позже будет сбор траектории glide-ввода.
                    if (keyAt(e.getX(i), e.getY(i)) !== kr) cancelPointer(id)
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                val id = e.getPointerId(e.actionIndex)
                val kr = pressed.remove(id)
                if (id == repeatPointerId) stopRepeat()
                if (kr != null) {
                    if (kr.key.kind != KeyKind.BACKSPACE) onKeyUp(kr)
                    invalidate()
                }
            }
            MotionEvent.ACTION_CANCEL -> {
                stopRepeat()
                pressed.clear()
                invalidate()
            }
        }
        return true
    }

    private fun cancelPointer(id: Int) {
        pressed.remove(id)
        if (id == repeatPointerId) stopRepeat()
        invalidate()
    }

    private fun onKeyDown(kr: KeyRect, pointerId: Int) {
        performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
        if (kr.key.kind == KeyKind.BACKSPACE) {
            listener?.onBackspace()
            stopRepeat()
            repeatPointerId = pointerId
            uiHandler.postDelayed(repeatRunnable, REPEAT_DELAY_MS)
        }
    }

    private fun onKeyUp(kr: KeyRect) {
        when (kr.key.kind) {
            KeyKind.CHAR -> {
                listener?.onText(labelFor(kr.key))
                if (shift == ShiftState.ONCE) shift = ShiftState.OFF
            }
            KeyKind.SPACE -> listener?.onSpace()
            KeyKind.ENTER -> listener?.onEnter()
            KeyKind.SHIFT -> shift = when (shift) {
                ShiftState.OFF -> ShiftState.ONCE
                ShiftState.ONCE -> ShiftState.CAPS
                ShiftState.CAPS -> ShiftState.OFF
            }
            KeyKind.TO_SYMBOLS -> {
                symbols = true
                rebuildRects()
            }
            KeyKind.TO_LETTERS -> {
                symbols = false
                rebuildRects()
            }
            else -> Unit
        }
    }

    private fun stopRepeat() {
        uiHandler.removeCallbacks(repeatRunnable)
        repeatPointerId = -1
    }

    private companion object {
        const val REPEAT_DELAY_MS = 400L
        const val REPEAT_INTERVAL_MS = 50L

        val COLOR_BG = 0xFF202124.toInt()
        val COLOR_KEY = 0xFF3C4043.toInt()
        val COLOR_KEY_SPECIAL = 0xFF2D2F31.toInt()
        val COLOR_KEY_PRESSED = 0xFF5F6368.toInt()
        val COLOR_KEY_ACCENT = 0xFF1E88E5.toInt()
        val COLOR_TEXT = 0xFFFFFFFF.toInt()
    }
}
