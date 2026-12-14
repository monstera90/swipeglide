package com.swipeglide
// Версия: 1.0 (14.12)

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.view.MotionEvent
import android.view.View

/**
 * Выбор цвета клавиатуры: бегунок яркости слева и цветовой круг.
 * Геометрия, картинка и расчёт цвета — в rust/src/color.rs.
 */
class ColorPickerView(context: Context) : View(context) {

    private val paint = Paint(Paint.FILTER_BITMAP_FLAG)
    private val target = Rect()
    private var part = 0

    init {
        Native.pickerSet(Prefs.color(context))
    }

    /** Вернуть стандартный цвет. */
    fun reset() {
        Prefs.setColor(context, 0)
        Native.pickerSet(0)
        invalidate()
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val width = getDefaultSize(suggestedMinimumWidth, widthMeasureSpec)
        val max = (200 * resources.displayMetrics.density).toInt()
        setMeasuredDimension(width, minOf(max, (width / ASPECT).toInt()))
    }

    override fun onDraw(canvas: Canvas) {
        val w = (height * ASPECT).toInt()
        // Считаем в половинном размере и растягиваем: так круг рисуется без задержек.
        val bw = w / 2
        val bh = height / 2
        if (bw <= 0 || bh <= 0) return
        val bitmap = Bitmap.createBitmap(Native.pickerPixels(bw, bh), bw, bh, Bitmap.Config.ARGB_8888)
        target.set(0, 0, w, height)
        canvas.drawBitmap(bitmap, null, target, paint)
    }

    override fun onTouchEvent(e: MotionEvent): Boolean {
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                part = Native.pickerHit(e.x, e.y, height.toFloat())
                if (part == 0) return false
                // Иначе ScrollView перехватит вертикальное движение бегунка.
                parent.requestDisallowInterceptTouchEvent(true)
                pick(e)
            }
            MotionEvent.ACTION_MOVE -> pick(e)
        }
        return true
    }

    private fun pick(e: MotionEvent) {
        Prefs.setColor(context, Native.pickerMove(part, e.x, e.y, height.toFloat()))
        invalidate()
    }

    private companion object {
        /** Ширина палитры к высоте: бегунок + промежуток + круг. */
        const val ASPECT = 1.28f
    }
}
