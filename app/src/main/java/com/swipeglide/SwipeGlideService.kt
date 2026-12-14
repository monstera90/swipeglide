package com.swipeglide
// Версия: 2.1 (14.12)

import android.inputmethodservice.InputMethodService
import android.graphics.Color
import android.os.Build
import android.view.View
import android.view.WindowInsetsController
import android.view.inputmethod.EditorInfo

/**
 * Сервис клавиатуры — оболочка, которую система создаёт по имени из манифеста.
 * Логика в Rust; Rust вызывает отсюда [commit], [sendKey], [editorAction] и [onLangChanged].
 */
class SwipeGlideService : InputMethodService() {

    private var keyboard: KeyboardView? = null

    override fun onCreate() {
        super.onCreate()
        navBarDark()
        // Словари читаются в фоне: набор от них пока не зависит.
        val app = applicationContext
        Thread { Dictionaries.load(app) }.start()
    }

    override fun onCreateInputView(): View {
        val view = KeyboardView(this, this)
        // Язык, выбранный в прошлый раз (по умолчанию русский).
        Native.setLang(Prefs.lang(this))
        Native.setAutoSpace(Prefs.autoSpace(this))
        keyboard = view
        return view
    }

    override fun onStartInputView(info: EditorInfo?, restarting: Boolean) {
        super.onStartInputView(info, restarting)
        // Галочку могли переключить на экране настроек, пока клавиатура была скрыта.
        Native.setAutoSpace(Prefs.autoSpace(this))
        // Без информации о поле Enter всегда вставляет перевод строки.
        Native.reset(info?.imeOptions ?: EditorInfo.IME_FLAG_NO_ENTER_ACTION)
        keyboard?.refreshInset()
        keyboard?.invalidate()
        navBarDark()
        lightNavIconsOff()
    }

    // Нижняя навигационная панель того же цвета, что и клавиатура (COLOR_BG в rust/src/keyboard.rs).
    @Suppress("DEPRECATION")
    private fun navBarDark() {
        runCatching {
            val w = window?.window ?: return
            w.navigationBarColor = NAV_BAR_COLOR
            if (Build.VERSION.SDK_INT >= 28) w.navigationBarDividerColor = NAV_BAR_COLOR
            if (Build.VERSION.SDK_INT >= 29) w.isNavigationBarContrastEnforced = false
        }
    }

    // Тёмный фон клавиатуры: иконки навигационной панели должны быть светлыми.
    private fun lightNavIconsOff() {
        if (Build.VERSION.SDK_INT >= 30) {
            runCatching {
                window?.window?.insetsController?.setSystemBarsAppearance(
                    0,
                    WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS,
                )
            }
        }
    }

    // Без полноэкранного режима в ландшафте.
    override fun onEvaluateFullscreenMode(): Boolean = false

    // Вызывается из Rust.
    fun commit(text: String) {
        currentInputConnection?.commitText(text, 1)
    }

    fun sendKey(keyCode: Int) {
        sendDownUpKeyEvents(keyCode)
    }

    fun editorAction(action: Int) {
        currentInputConnection?.performEditorAction(action)
    }

    /** Язык переключили свайпом по пробелу: запоминаем выбор. */
    fun onLangChanged(code: Int) {
        Prefs.setLang(this, code)
    }

    private companion object {
        val NAV_BAR_COLOR: Int = Color.parseColor("#202124")
    }
}
