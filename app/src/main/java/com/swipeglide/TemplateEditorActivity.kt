package com.swipeglide
// Версия: 1.0 (15.12)

import android.app.Activity
import android.app.AlertDialog
import android.os.Bundle
import android.text.InputFilter
import android.text.InputType
import android.view.Gravity
import android.view.WindowManager
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast

/**
 * Редактор шаблона сообщения. Открывается из панели шаблонов клавиатуры: кнопка «＋» — новый шаблон
 * (`EXTRA_INDEX` = −1), долгое нажатие на карточку — правка или удаление шаблона с этим номером.
 * Интерфейс строится в коде, без файлов разметки.
 */
class TemplateEditorActivity : Activity() {

    private lateinit var store: TemplateStore
    private lateinit var edit: EditText
    private var index = -1

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        store = TemplateStore(this)
        val requested = intent.getIntExtra(EXTRA_INDEX, -1)
        // Шаблон могли убрать, пока редактор открывался: тогда это снова новый шаблон.
        val current = if (requested >= 0) store.get(requested) else null
        index = if (current != null) requested else -1
        title = if (index >= 0) "Шаблон" else "Новый шаблон"

        val density = resources.displayMetrics.density
        val pad = (16 * density).toInt()

        val hint = TextView(this).apply {
            text = "Этот текст вставится в поле ввода одним нажатием на карточку шаблона."
            textSize = 14f
        }
        edit = EditText(this).apply {
            inputType = InputType.TYPE_CLASS_TEXT or
                InputType.TYPE_TEXT_FLAG_MULTI_LINE or
                InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
            minLines = 5
            gravity = Gravity.TOP or Gravity.START
            filters = arrayOf(InputFilter.LengthFilter(TemplateStore.MAX_TEXT))
            this.hint = "Текст шаблона"
            if (current != null) {
                setText(current)
                setSelection(current.length)
            }
        }
        val saveButton = Button(this).apply {
            text = "Сохранить"
            setOnClickListener { this@TemplateEditorActivity.save() }
        }
        val buttons = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            addView(saveButton, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
            if (index >= 0) {
                val deleteButton = Button(this@TemplateEditorActivity).apply {
                    text = "Удалить"
                    setOnClickListener { this@TemplateEditorActivity.confirmDelete() }
                }
                addView(deleteButton, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
            }
            val cancelButton = Button(this@TemplateEditorActivity).apply {
                text = "Отмена"
                setOnClickListener { this@TemplateEditorActivity.finish() }
            }
            addView(cancelButton, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        }
        val column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(pad, pad, pad, pad)
            addView(hint)
            addView(
                edit,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { topMargin = pad / 2 },
            )
            addView(
                buttons,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { topMargin = pad / 2 },
            )
        }
        setContentView(ScrollView(this).apply { addView(column) })
        window.setSoftInputMode(
            WindowManager.LayoutParams.SOFT_INPUT_STATE_VISIBLE or
                WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE,
        )
        edit.requestFocus()
    }

    private fun save() {
        val text = edit.text.toString()
        if (text.isBlank()) {
            Toast.makeText(this, "Введите текст шаблона.", Toast.LENGTH_SHORT).show()
            return
        }
        val saved = if (index >= 0) store.update(index, text) else store.add(text)
        if (!saved) {
            val message = if (index < 0 && store.size() >= TemplateStore.MAX) {
                "Уже ${TemplateStore.MAX} шаблонов. Удалите ненужный: удержите его карточку."
            } else {
                "Не удалось сохранить шаблон."
            }
            Toast.makeText(this, message, Toast.LENGTH_LONG).show()
            return
        }
        finish()
    }

    private fun confirmDelete() {
        AlertDialog.Builder(this)
            .setMessage("Удалить этот шаблон?")
            .setPositiveButton("Удалить") { _, _ ->
                store.remove(index)
                finish()
            }
            .setNegativeButton("Отмена", null)
            .show()
    }

    companion object {
        /** Номер шаблона для правки; −1 или нет значения — новый шаблон. */
        const val EXTRA_INDEX = "index"
    }
}
