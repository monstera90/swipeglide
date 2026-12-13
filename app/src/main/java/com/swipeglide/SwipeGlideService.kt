package com.swipeglide
// Версия: 1.2 (13.12)

import android.inputmethodservice.InputMethodService
import android.graphics.Color
import android.os.Build
import android.view.View
import android.view.WindowInsetsController
import android.view.inputmethod.EditorInfo

/**
 * Сервис клавиатуры — оболочка, которую система создаёт по имени из манифеста.
 * Логика в Rust; Rust вызывает отсюда [commit], [sendKey] и [editorAction].
 */
class SwipeGlideService : InputMethodService() {

    private var keyboard: KeyboardView? = null

    override fun onCreate() {
        super.onCreate()
        navBarDark()
    }

    override fun onCreateInputView(): View {
        val view = KeyboardView(this, this)
        keyboard = view
        return view
    }

    override fun onStartInputView(info: EditorInfo?, restarting: Boolean) {
        super.onStartInputView(info, restarting)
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

    private companion object {
        val NAV_BAR_COLOR: Int = Color.parseColor("#202124")
    }
}
