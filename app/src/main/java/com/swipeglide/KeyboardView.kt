package com.swipeglide

import android.content.Context
import android.graphics.Canvas
import android.os.Build
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.WindowInsets

/**
 * Оболочка над Rust: отдаёт касания и Canvas в libswipeglide.so.
 * Раскладка, геометрия, Shift, повтор Backspace и отрисовка — в rust/src.
 */
class KeyboardView(context: Context, service: SwipeGlideService) : View(context) {

    private val ticker = object : Runnable {
        override fun run() {
            if (Native.tick(SystemClock.uptimeMillis())) postDelayed(this, TICK_MS)
        }
    }

    init {
        val density = resources.displayMetrics.density
        Native.attach(service, this, density, density * resources.configuration.fontScale)

        // Android 15+: окно клавиатуры рисуется под навигационной панелью.
        setOnApplyWindowInsetsListener { _, insets ->
            val bottom = if (Build.VERSION.SDK_INT >= 30) {
                insets.getInsets(WindowInsets.Type.navigationBars()).bottom
            } else {
                0
            }
            if (Native.setInset(bottom)) requestLayout()
            insets
        }
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        setMeasuredDimension(getDefaultSize(suggestedMinimumWidth, widthMeasureSpec), Native.height())
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        requestApplyInsets()
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        Native.resize(w, h)
    }

    override fun onDetachedFromWindow() {
        removeCallbacks(ticker)
        Native.touch(3, 0, 0f, 0f, SystemClock.uptimeMillis())
        super.onDetachedFromWindow()
    }

    override fun onDraw(canvas: Canvas) {
        Native.draw(canvas)
    }

    override fun onTouchEvent(e: MotionEvent): Boolean {
        val t = e.eventTime
        var flags = 0
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                val i = e.actionIndex
                flags = Native.touch(0, e.getPointerId(i), e.getX(i), e.getY(i), t)
            }
            MotionEvent.ACTION_MOVE -> {
                for (i in 0 until e.pointerCount) {
                    flags = flags or Native.touch(2, e.getPointerId(i), e.getX(i), e.getY(i), t)
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                val i = e.actionIndex
                flags = Native.touch(1, e.getPointerId(i), e.getX(i), e.getY(i), t)
            }
            MotionEvent.ACTION_CANCEL -> flags = Native.touch(3, 0, 0f, 0f, t)
        }
        if ((flags and 1) != 0) invalidate()
        if ((flags and 2) != 0) {
            removeCallbacks(ticker)
            postDelayed(ticker, TICK_MS)
        }
        return true
    }

    private companion object {
        const val TICK_MS = 20L
    }
}
