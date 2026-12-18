package com.swipeglide
// Версия: 1.7 (18.12)

import android.content.Context
import android.graphics.Canvas
import android.os.Build
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.WindowInsets
import android.view.WindowManager

/**
 * Оболочка над Rust: отдаёт касания и Canvas в libswipeglide.so.
 * Раскладка, геометрия, Shift, повтор Backspace и отрисовка — в rust/src.
 */
class KeyboardView(context: Context, private val service: SwipeGlideService) : View(context) {

    // Содержимое карточек буфера обмена и шаблонов рисуется поверх того, что нарисовал Rust.
    private val clipPanel = ClipboardPanel(context)

    // Какое меню (буфер / шаблоны) было открыто в момент нажатия: повторное нажатие на ту же кнопку его прячет.
    private var panelAtDown: PanelOverlay.Kind? = null

    private val ticker = object : Runnable {
        override fun run() {
            if (Native.tick(SystemClock.uptimeMillis())) postDelayed(this, TICK_MS)
        }
    }

    init {
        val density = resources.displayMetrics.density
        Native.attach(service, this, density, density * resources.configuration.fontScale)
        Native.setScreenHeight(screenHeight())

        // Android 15+: окно клавиатуры рисуется под навигационной панелью.
        setOnApplyWindowInsetsListener { _, insets ->
            val fromInsets = if (Build.VERSION.SDK_INT >= 30) {
                maxOf(
                    insets.getInsets(WindowInsets.Type.navigationBars()).bottom,
                    insets.getInsets(WindowInsets.Type.systemBars()).bottom,
                    insets.getInsets(WindowInsets.Type.tappableElement()).bottom,
                )
            } else {
                0
            }
            applyInset(fromInsets)
            insets
        }
    }

    /**
     * Отступ снизу под навигационную панель. Окно клавиатуры не всегда получает инсеты
     * (их забирает оболочка InputMethodService), поэтому на Android 15+ высота панели
     * берётся и напрямую у системы; в расчёт идёт большее значение.
     */
    private fun applyInset(fromInsets: Int) {
        var bottom = fromInsets
        if (Build.VERSION.SDK_INT >= 35) bottom = maxOf(bottom, systemNavBarHeight())
        if (Native.setInset(bottom)) requestLayout()
    }

    /** Высота экрана: окно клавиатуры в плавающем режиме занимает её часть (место для перетаскивания). */
    private fun screenHeight(): Int {
        if (Build.VERSION.SDK_INT >= 30) {
            val h = runCatching {
                context.getSystemService(WindowManager::class.java).currentWindowMetrics.bounds.height()
            }.getOrDefault(0)
            if (h > 0) return h
        }
        return resources.displayMetrics.heightPixels
    }

    /** Режим (обычный / плавающий) или положение панели изменились: пересчитать высоту окна и область касаний. */
    fun onLayoutModeChanged() {
        requestLayout()
        invalidate()
    }

    /** Повторно вычислить отступ (при показе клавиатуры, повороте, смене режима навигации). */
    fun refreshInset() {
        if (Native.setScreenHeight(screenHeight())) requestLayout()
        val fromInsets = if (Build.VERSION.SDK_INT >= 30) {
            rootWindowInsets?.getInsets(WindowInsets.Type.navigationBars())?.bottom ?: 0
        } else {
            0
        }
        applyInset(fromInsets)
        requestApplyInsets()
    }

    private fun systemNavBarHeight(): Int {
        val fromMetrics = runCatching {
            val wm = context.getSystemService(WindowManager::class.java)
            wm.currentWindowMetrics.windowInsets
                .getInsetsIgnoringVisibility(WindowInsets.Type.navigationBars()).bottom
        }.getOrDefault(0)
        if (fromMetrics > 0) return fromMetrics

        // Запасной путь: размеры из ресурсов системы (кнопки или жесты).
        return runCatching {
            val res = resources
            val modeId = res.getIdentifier("config_navBarInteractionMode", "integer", "android")
            val gestural = modeId != 0 && res.getInteger(modeId) == 2
            val name = if (gestural) "navigation_bar_gesture_height" else "navigation_bar_height"
            val id = res.getIdentifier(name, "dimen", "android")
            if (id != 0) res.getDimensionPixelSize(id) else 0
        }.getOrDefault(0)
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        setMeasuredDimension(getDefaultSize(suggestedMinimumWidth, widthMeasureSpec), Native.height())
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        refreshInset()
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        Native.resize(w, h)
    }

    override fun onDetachedFromWindow() {
        service.panels.close()
        removeCallbacks(ticker)
        Native.touch(3, 0, 0f, 0f, SystemClock.uptimeMillis())
        super.onDetachedFromWindow()
    }

    override fun onDraw(canvas: Canvas) {
        Native.draw(canvas)
        if (Native.clipOpen()) clipPanel.draw(canvas, service.clipboard)
        if (Native.tmplOpen()) clipPanel.drawTemplates(canvas, service.templates.snapshot())
    }

    override fun onTouchEvent(e: MotionEvent): Boolean {
        // Хвостик изменения размера меняет высоту окна, и координаты внутри него съезжают:
        // сообщаем, где окно на экране, чтобы палец считался в координатах экрана.
        Native.setScreenOffset(e.rawY - e.y)
        val t = e.eventTime
        var flags = 0
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                // Любое касание клавиатуры закрывает меню шаблонов / буфера над ней (кроме правки шаблона:
                // тогда клавиатура набирает текст в поле меню). Что было открыто, запоминаем: если нажата
                // кнопка того же меню, оно должно спрятаться, а не открыться заново.
                if (e.actionMasked == MotionEvent.ACTION_DOWN) panelAtDown = service.panels.shownKind
                service.panels.onKeyboardTouch()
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
        // Нажали 📋 или 📝: содержимое показывает меню над клавиатурой (PanelOverlay), а сама
        // клавиатура сразу возвращается к буквам.
        if (e.actionMasked == MotionEvent.ACTION_UP || e.actionMasked == MotionEvent.ACTION_POINTER_UP) {
            val panel = when {
                Native.clipOpen() -> PanelOverlay.Kind.CLIPBOARD
                Native.tmplOpen() -> PanelOverlay.Kind.TEMPLATES
                else -> null
            }
            if (panel != null) {
                Native.closePanels()
                flags = flags or 1
                if (panel == panelAtDown) {
                    // Повторное нажатие на ту же кнопку: меню прячется (кнопка при этом не подсвечивается).
                    service.panels.close()
                } else {
                    service.panels.show(this, panel)
                }
            }
        }
        if (e.actionMasked == MotionEvent.ACTION_UP || e.actionMasked == MotionEvent.ACTION_CANCEL) panelAtDown = null
        if ((flags and 1) != 0) invalidate()
        if ((flags and 2) != 0) {
            removeCallbacks(ticker)
            postDelayed(ticker, TICK_MS)
        }
        // Панель перетащили или изменилась высота клавиатуры: пересчитать размер окна и область касаний
        // (SwipeGlideService.onComputeInsets).
        if ((flags and 4) != 0) requestLayout()
        return true
    }

    private companion object {
        const val TICK_MS = 20L
    }
}
