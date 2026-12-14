package com.swipeglide
// Версия: 1.1 (14.12)

import android.app.Activity
import android.os.Bundle
import android.view.View
import android.widget.CheckBox

/** Экран-помощник: интерфейс строится в Rust (rust/src/settings.rs), здесь только оболочка. */
class SettingsActivity : Activity(), View.OnClickListener {

    private val updater by lazy { Updater(this) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Словари нужны до построения экрана: он показывает, сколько слов загружено.
        Dictionaries.load(this)
        Native.settingsCreate(this)
        // Галочку создаёт Rust, а её состояние хранится в настройках.
        findViewById<CheckBox>(ID_AUTO_SPACE)?.isChecked = Prefs.autoSpace(this)
        // При каждом открытии экрана тихо проверяем, нет ли новой сборки на GitHub.
        updater.check(manual = false)
    }

    /** Вызывается из Rust по кнопке «Проверить обновления». */
    fun checkForUpdate() {
        updater.check(manual = true)
    }

    override fun onClick(v: View) {
        if (v.id == ID_AUTO_SPACE) {
            Prefs.setAutoSpace(this, (v as CheckBox).isChecked)
            return
        }
        Native.settingsClick(this, v.id)
    }

    private companion object {
        /** Совпадает с ID_AUTO_SPACE в rust/src/settings.rs. */
        const val ID_AUTO_SPACE = 1005
    }
}
