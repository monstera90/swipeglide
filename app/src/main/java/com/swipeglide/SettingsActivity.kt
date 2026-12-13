package com.swipeglide

import android.app.Activity
import android.os.Bundle
import android.view.View

/** Экран-помощник: интерфейс строится в Rust (rust/src/settings.rs), здесь только оболочка. */
class SettingsActivity : Activity(), View.OnClickListener {

    private val updater by lazy { Updater(this) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Native.settingsCreate(this)
        // При каждом открытии экрана тихо проверяем, нет ли новой сборки на GitHub.
        updater.check(manual = false)
    }

    /** Вызывается из Rust по кнопке «Проверить обновления». */
    fun checkForUpdate() {
        updater.check(manual = true)
    }

    override fun onClick(v: View) {
        Native.settingsClick(this, v.id)
    }
}
