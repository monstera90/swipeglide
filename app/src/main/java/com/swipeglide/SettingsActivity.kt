package com.swipeglide
// Версия: 1.10 (17.12)

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.view.View
import android.widget.CheckBox
import android.widget.TextView
import android.widget.Toast

/** Экран-помощник: интерфейс строится в Rust (rust/src/settings.rs), здесь только оболочка. */
class SettingsActivity : Activity(), View.OnClickListener {

    // Итог проверки показывается в строке статуса, которую создаёт Rust.
    private val updater by lazy {
        Updater(this) { text -> findViewById<TextView>(ID_UPDATE_STATUS)?.text = text }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Словари нужны до построения экрана: он показывает, сколько слов загружено.
        Dictionaries.load(this)
        Native.settingsCreate(this)
        // При каждом открытии экрана тихо проверяем, нет ли новой сборки на GitHub.
        // Проверка вручную — кнопка в меню самой клавиатуры (SwipeGlideService.checkForUpdate).
        updater.check(manual = false)
    }

    // В onResume: синхронизация могла изменить настройки, пока был открыт её экран.
    override fun onResume() {
        super.onResume()
        // Галочку создаёт Rust, а её состояние хранится в настройках.
        findViewById<CheckBox>(ID_EXTRA_ROW)?.isChecked = Prefs.extraRow(this)
        findViewById<CheckBox>(ID_AUTO_SPACE)?.isChecked = Prefs.autoSpace(this)
        findViewById<CheckBox>(ID_LEARN_WORDS)?.isChecked = Prefs.learnWords(this)
        findViewById<CheckBox>(ID_SHOW_ICON)?.isChecked = Prefs.showIcon(this)
    }

    /** Вызывается из Rust по кнопке «Очистить мои слова». */
    fun clearUserWords() {
        UserWords.clear(this)
        Toast.makeText(this, "Личные слова удалены", Toast.LENGTH_SHORT).show()
    }

    override fun onClick(v: View) {
        if (v.id == ID_SYNC) {
            startActivity(Intent(this, SyncActivity::class.java))
            return
        }
        if (v.id == ID_EXTRA_ROW) {
            Prefs.setExtraRow(this, (v as CheckBox).isChecked)
            return
        }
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
        Native.settingsClick(this, v.id)
    }

    private companion object {
        /** Совпадает с ID_EXTRA_ROW в rust/src/settings.rs. */
        const val ID_EXTRA_ROW = 1011

        /** Совпадает с ID_SYNC в rust/src/settings.rs. */
        const val ID_SYNC = 1012

        /** Совпадает с ID_AUTO_SPACE в rust/src/settings.rs. */
        const val ID_AUTO_SPACE = 1005

        /** Совпадает с ID_LEARN_WORDS в rust/src/settings.rs. */
        const val ID_LEARN_WORDS = 1006

        /** Совпадает с ID_UPDATE_STATUS в rust/src/settings.rs. */
        const val ID_UPDATE_STATUS = 1004

        /** Совпадает с ID_SHOW_ICON в rust/src/settings.rs. */
        const val ID_SHOW_ICON = 1010
    }
}
