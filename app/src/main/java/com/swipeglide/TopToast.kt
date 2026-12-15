package com.swipeglide
// Версия: 1.0 (15.12)

import android.content.Context
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.WindowInsets
import android.view.WindowManager
import android.widget.PopupWindow
import android.widget.TextView
import android.widget.Toast

/**
 * Свой тост: плашка в верхней части экрана, нарисованная приложением. ВСЕ всплывающие сообщения
 * клавиатуры показываем только так (а не Toast.makeText): системный тост рисуется внизу, поверх самой
 * клавиатуры, а у приложений, которые не на экране, Android 11+ вообще не даёт задать ему вид.
 *
 * Плашка — PopupWindow, прикреплённое к окну клавиатуры: оно не отнимает касания (пальцы проходят
 * в приложение) и не забирает фокус. Новое сообщение заменяет прежнее. Если клавиатуры на экране нет
 * (прикрепиться не к чему), показывается обычный системный тост — чтобы сообщение не потерялось.
 */
class TopToast(context: Context) {

    private val ctx: Context = context
    private val handler = Handler(Looper.getMainLooper())
    private var popup: PopupWindow? = null
    private val hide = Runnable { dismiss() }

    /** [anchor] — любой показанный на экране вид клавиатуры; [long] — держать дольше (3,5 с вместо 2 с). */
    fun show(anchor: View?, text: String, long: Boolean = false) {
        dismiss()
        if (text.isEmpty()) return
        if (anchor == null || !anchor.isAttachedToWindow || anchor.windowToken == null) {
            fallback(text, long)
            return
        }
        val density = ctx.resources.displayMetrics.density
        val view = TextView(ctx).apply {
            this.text = text
            setTextColor(Color.WHITE)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f)
            gravity = Gravity.CENTER
            val h = (16 * density).toInt()
            val v = (10 * density).toInt()
            setPadding(h, v, h, v)
            maxWidth = (screenWidth() * 0.9f).toInt()
            background = GradientDrawable().apply {
                setColor(BG_COLOR)
                cornerRadius = 22 * density
            }
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
            // Пока плашку не поставили на место, её не видно.
            alpha = 0f
        }
        val window = PopupWindow(view, ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
            isFocusable = false
            isTouchable = false
            isClippingEnabled = false
        }
        // Нужная верхняя граница плашки в координатах экрана: под строкой состояния и вырезом.
        val wantTop = topInset() + (8 * density).toInt()
        try {
            window.showAtLocation(anchor, Gravity.TOP or Gravity.CENTER_HORIZONTAL, 0, wantTop)
        } catch (e: RuntimeException) {
            fallback(text, long)
            return
        }
        popup = window
        // От чего считается отступ у окна, прикреплённого к окну клавиатуры, зависит от версии системы:
        // поэтому после первой раскладки смотрим, где плашка оказалась на самом деле, и сдвигаем.
        view.post {
            if (popup !== window) return@post
            val at = IntArray(2)
            view.getLocationOnScreen(at)
            val dy = wantTop - at[1]
            if (dy != 0) {
                runCatching { window.update(0, wantTop + dy, -1, -1) }
                view.postDelayed({ view.alpha = 1f }, SETTLE_MS)
            } else {
                view.alpha = 1f
            }
        }
        handler.postDelayed(hide, if (long) LONG_MS else SHORT_MS)
    }

    /** Убрать плашку сразу (клавиатуру скрыли или закрыли). */
    fun dismiss() {
        handler.removeCallbacks(hide)
        popup?.let { runCatching { it.dismiss() } }
        popup = null
    }

    private fun fallback(text: String, long: Boolean) {
        Toast.makeText(ctx, text, if (long) Toast.LENGTH_LONG else Toast.LENGTH_SHORT).show()
    }

    private fun screenWidth(): Int {
        if (Build.VERSION.SDK_INT >= 30) {
            val w = runCatching {
                ctx.getSystemService(WindowManager::class.java).currentWindowMetrics.bounds.width()
            }.getOrDefault(0)
            if (w > 0) return w
        }
        return ctx.resources.displayMetrics.widthPixels
    }

    /** Высота строки состояния (или выреза экрана, если он больше), px. */
    private fun topInset(): Int {
        var top = 0
        if (Build.VERSION.SDK_INT >= 30) {
            top = runCatching {
                val wm = ctx.getSystemService(WindowManager::class.java)
                wm.currentWindowMetrics.windowInsets
                    .getInsetsIgnoringVisibility(WindowInsets.Type.statusBars() or WindowInsets.Type.displayCutout()).top
            }.getOrDefault(0)
        }
        if (top > 0) return top
        return runCatching {
            val id = ctx.resources.getIdentifier("status_bar_height", "dimen", "android")
            if (id != 0) ctx.resources.getDimensionPixelSize(id) else 0
        }.getOrDefault(0)
    }

    private companion object {
        const val SHORT_MS = 2000L
        const val LONG_MS = 3500L
        const val SETTLE_MS = 60L
        val BG_COLOR: Int = Color.parseColor("#E6202124")
    }
}
