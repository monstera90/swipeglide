package com.swipeglide

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.provider.Settings
import android.view.inputmethod.InputMethodManager
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

/** Экран-помощник: включить клавиатуру, выбрать её и проверить набор. */
class SettingsActivity : Activity() {

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val d = resources.displayMetrics.density
        fun dp(v: Int): Int = (v * d).toInt()

        val column = LinearLayout(this)
        column.orientation = LinearLayout.VERTICAL
        column.setPadding(dp(16), dp(16), dp(16), dp(16))

        val intro = TextView(this)
        intro.text = "SwipeGlide — клавиатура (каркас).\n\n" +
            "1. Включите её в настройках.\n" +
            "2. Выберите её как текущую.\n" +
            "3. Нажмите в поле ниже и проверьте набор."
        intro.textSize = 16f
        column.addView(intro)

        val enable = Button(this)
        enable.text = "1. Включить клавиатуру"
        enable.setOnClickListener {
            startActivity(Intent(Settings.ACTION_INPUT_METHOD_SETTINGS))
        }
        column.addView(enable)

        val choose = Button(this)
        choose.text = "2. Выбрать SwipeGlide"
        choose.setOnClickListener {
            val imm = getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager
            imm.showInputMethodPicker()
        }
        column.addView(choose)

        val field = EditText(this)
        field.hint = "Здесь можно проверить набор"
        column.addView(field)

        val scroll = ScrollView(this)
        scroll.fitsSystemWindows = true
        scroll.addView(column)
        setContentView(scroll)
    }
}
