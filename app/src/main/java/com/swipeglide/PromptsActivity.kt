package com.swipeglide
// Версия: 1.1 (17.12)

import android.app.Activity
import android.app.AlertDialog
import android.graphics.Typeface
import android.os.Bundle
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

/** Экран промптов: правки сохраняются сразу и действуют со следующего запроса. */
class PromptsActivity : Activity() {

    private val fields = mutableMapOf<String, EditText>()

    private fun dp(value: Int) = (value * resources.displayMetrics.density).toInt()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(8), dp(20), dp(32))
        }
        column.addView(TextView(this).apply {
            text = "Промпты"
            textSize = 26f
            setTypeface(typeface, Typeface.BOLD)
        })
        column.addView(TextView(this).apply {
            text = "Изменения сохраняются сразу. Пустое поле означает промпт по умолчанию. " +
                "К «→» добавляются промпты выбранных длины и стиля, к «↻» — промпт переписывания в текущем стиле."
            textSize = 14f
        })
        column.addView(Button(this).apply {
            text = "Сбросить всё к промптам по умолчанию"
            setOnClickListener { confirmReset() }
        })
        for (item in Prompts.items) {
            column.addView(TextView(this).apply {
                text = item.title
                textSize = 18f
                setTypeface(typeface, Typeface.BOLD)
                setPadding(0, dp(20), 0, dp(4))
            })
            val field = EditText(this).apply {
                setText(Prompts.get(this@PromptsActivity, item.key))
                textSize = 14f
                inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or
                    InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
                addTextChangedListener(object : TextWatcher {
                    override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
                    override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
                    override fun afterTextChanged(s: Editable?) {
                        Prompts.set(this@PromptsActivity, item.key, s.toString())
                    }
                })
            }
            fields[item.key] = field
            column.addView(field)
        }
        setContentView(ScrollView(this).apply {
            fitsSystemWindows = true
            addView(column)
        })
    }

    private fun confirmReset() {
        AlertDialog.Builder(this)
            .setMessage("Сбросить все промпты? Ваши правки будут удалены.")
            .setPositiveButton("Сбросить") { _, _ ->
                for (item in Prompts.items) fields[item.key]?.setText(item.default)
                Prompts.reset(this)
            }
            .setNegativeButton("Отмена", null)
            .show()
    }
}
