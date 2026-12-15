package com.swipeglide
// Версия: 1.4 (15.12)

import android.app.Activity
import android.os.Bundle
import android.view.View
import android.widget.CheckBox
import android.widget.Toast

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
        findViewById<CheckBox>(ID_LEARN_WORDS)?.isChecked = Prefs.learnWords(this)
        findViewById<CheckBox>(ID_SHOW_ICON)?.isChecked = Prefs.showIcon(this)
        // При каждом открытии экрана тихо проверяем, нет ли новой сборки на GitHub.
        updater.check(manual = false)
    }

    /** Вызывается из Rust по кнопке «Проверить обновления». */
    fun checkForUpdate() {
        updater.check(manual = true)
    }

    /** Вызывается из Rust по кнопке «Очистить мои слова». */
    fun clearUserWords() {
        UserWords.clear(this)
        Toast.makeText(this, "Личные слова удалены", Toast.LENGTH_SHORT).show()
    }

    override fun onClick(v: View) {
        if (v.id == ID_AUTO_SPACE) {
            Prefs.setAutoSpace(this, (v as CheckBox).isChecked)
            return
        }
        if (v.id == ID_LEARN_WORDS) {
            Prefs.setLearnWords(this, (v as CheckBox).isChecked)
            return
        }
        if (v.id == ID_SHOW_ICON) {
            val show = (v as CheckBox).isChecked
            Prefs.setShowIcon(this, show)
            if (!show) {
                Toast.makeText(
                    this,
                    "Ярлык скрыт. Настройки открываются из настроек клавиатур системы или кнопкой «⚙» в меню клавиатуры",
                    Toast.LENGTH_LONG,
                ).show()
            }
            return
        }
        if (v.id == ID_RESET_COLOR) {
            findViewById<ColorPickerView>(ID_COLOR)?.reset()
            return
        }
        Native.settingsClick(this, v.id)
    }

    private companion object {
        /** Совпадает с ID_AUTO_SPACE в rust/src/settings.rs. */
        const val ID_AUTO_SPACE = 1005

        /** Совпадает с ID_LEARN_WORDS в rust/src/settings.rs. */
        const val ID_LEARN_WORDS = 1006

        /** Совпадает с ID_SHOW_ICON в rust/src/settings.rs. */
        const val ID_SHOW_ICON = 1010

        /** Совпадают с ID_COLOR и ID_RESET_COLOR в rust/src/settings.rs. */
        const val ID_COLOR = 1008
        const val ID_RESET_COLOR = 1009
    }
}
