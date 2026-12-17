package com.swipeglide
// Версия: 2.4 (17.12)

import android.app.Activity
import android.content.Intent
import android.graphics.Typeface
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.InputType
import android.widget.Button
import android.widget.CheckBox
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.RadioButton
import android.widget.RadioGroup
import android.widget.ScrollView
import android.widget.TextView

/**
 * Полноэкранная вкладка «Нейросеть»: модель, стиль, продолжение, производительность и поле для пробы.
 * Всё сохраняется сразу, кнопки «Сохранить» нет.
 */
class AiModelActivity : Activity() {

    private val handler = Handler(Looper.getMainLooper())
    private lateinit var column: LinearLayout
    private lateinit var status: TextView
    private lateinit var choose: Button
    private lateinit var remove: Button

    private val refresh = object : Runnable {
        override fun run() {
            update()
            handler.postDelayed(this, 500)
        }
    }

    private fun dp(value: Int) = (value * resources.displayMetrics.density).toInt()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(8), dp(20), dp(32))
        }
        header("Нейросеть", 26f)
        note("Кнопки дополнительного ряда: «AI» — этот экран, «→» — продолжить предложение, «✓» — исправить " +
            "ошибки в выделенном или последнем предложении, «🙂» — расставить смайлики, «↻» — переписать выделенное или весь текст в текущем " +
            "стиле, «✍» — дописать задачу, крайняя справа — стиль. Всё считается на устройстве.")
        column.addView(CheckBox(this).apply {
            text = "Дополнительный ряд кнопок клавиатуры (без него AI-функции недоступны)"
            isChecked = Prefs.extraRow(this@AiModelActivity)
            setOnCheckedChangeListener { _, on -> Prefs.setExtraRow(this@AiModelActivity, on) }
        })

        button("Промпты функций →") { startActivity(Intent(this, PromptsActivity::class.java)) }

        header("Модель")
        status = note("")
        choose = button("Выбрать файл .litertlm") {
            val intent = Intent(Intent.ACTION_OPEN_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE)
                .setType("*/*")
            runCatching { startActivityForResult(intent, REQUEST_MODEL) }
        }
        remove = button("Удалить модель из приложения") {
            ModelStore.delete(this)
            update()
        }

        header("Стиль")
        note("Для «→» и «↻». Исправление лишь убирает ошибки; «↻» не работает со стилем «Как у автора».")
        options(AiStyles.styles, Prefs.aiStyle(this)) { Prefs.setAiStyle(this, it) }

        header("Длина продолжения")
        options(AiStyles.lengths, Prefs.aiLength(this)) { Prefs.setAiLength(this, it) }

        header("Характер продолжения")
        options(
            listOf(
                AiStyles.Option("Предсказуемо", "Самые ожидаемые слова."),
                AiStyles.Option("Обычно", "Подходит большинству."),
                AiStyles.Option("Смелее", "Разнообразнее, но чаще мимо."),
            ),
            Prefs.aiCreativity(this),
        ) { Prefs.setAiCreativity(this, it) }

        header("Держать модель в памяти")
        note("Дольше — быстрее повторные запросы, но память занята.")
        val minutes = listOf(1, 5, 15)
        options(
            minutes.map { AiStyles.Option("$it мин", "") },
            minutes.indexOf(Prefs.aiIdleMinutes(this)).coerceAtLeast(0),
        ) { Prefs.setAiIdleMinutes(this, minutes[it]) }

        column.addView(CheckBox(this).apply {
            text = "Считать на GPU (быстрее, но работает не на всех устройствах)"
            isChecked = Prefs.aiGpu(this@AiModelActivity)
            setOnCheckedChangeListener { _, on ->
                Prefs.setAiGpu(this@AiModelActivity, on)
                AiFixer.unload()
            }
        })

        header("Попробовать")
        column.addView(EditText(this).apply {
            hint = "Напишите здесь и нажмите «→», «✓», «🙂», «↻» или «✍»"
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or
                InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
            minLines = 3
        })

        setContentView(ScrollView(this).apply {
            fitsSystemWindows = true
            addView(column)
        })
    }

    private fun header(title: String, size: Float = 18f) {
        column.addView(TextView(this).apply {
            text = title
            textSize = size
            setTypeface(typeface, Typeface.BOLD)
            setPadding(0, dp(20), 0, dp(4))
        })
    }

    private fun note(value: String): TextView = TextView(this).apply {
        text = value
        textSize = 14f
        setPadding(0, 0, 0, dp(6))
        column.addView(this)
    }

    private fun button(title: String, onClick: () -> Unit): Button = Button(this).apply {
        text = title
        setOnClickListener { onClick() }
        column.addView(this)
    }

    private fun options(list: List<AiStyles.Option>, selected: Int, onPick: (Int) -> Unit) {
        val group = RadioGroup(this)
        list.forEachIndexed { index, option ->
            group.addView(RadioButton(this).apply {
                id = android.view.View.generateViewId()
                text = if (option.note.isEmpty()) option.title else "${option.title}\n${option.note}"
                textSize = 15f
                setPadding(dp(8), dp(8), 0, dp(8))
                setOnClickListener { onPick(index) }
            })
        }
        (group.getChildAt(selected.coerceIn(0, list.lastIndex)) as RadioButton).let { group.check(it.id) }
        column.addView(group)
    }

    override fun onResume() {
        super.onResume()
        refresh.run()
    }

    override fun onPause() {
        handler.removeCallbacks(refresh)
        super.onPause()
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        val uri = data?.data ?: return
        if (requestCode == REQUEST_MODEL && resultCode == RESULT_OK) ModelStore.import(this, uri)
    }

    private fun update() {
        val file = ModelStore.file(this)
        val current = if (file.isFile) {
            "Подключена: ${ModelStore.name(this)} (${file.length() / 1_000_000} МБ)"
        } else {
            "Не подключена. Скачайте, например, gemma-4-E2B-it.litertlm с huggingface.co/litert-community " +
                "и выберите файл. После копирования оригинал можно удалить."
        }
        status.text = when {
            ModelStore.copying -> "Копирую модель: ${ModelStore.progress}%"
            ModelStore.error != null -> "Ошибка: ${ModelStore.error}\n$current"
            else -> current
        }
        choose.isEnabled = !ModelStore.copying
        remove.isEnabled = !ModelStore.copying && file.isFile
    }

    private companion object {
        const val REQUEST_MODEL = 1
    }
}
