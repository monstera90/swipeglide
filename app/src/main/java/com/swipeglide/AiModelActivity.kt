package com.swipeglide
// Версия: 2.15 (19.12)

import android.app.Activity
import android.app.AlertDialog
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.Typeface
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.widget.Button
import android.widget.CheckBox
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.RadioButton
import android.widget.RadioGroup
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast

/**
 * Полноэкранная вкладка «Нейросеть»: модель, стиль, продолжение, производительность и поле для пробы.
 * Всё сохраняется сразу, кнопки «Сохранить» нет.
 */
class AiModelActivity : Activity() {

    private val handler = Handler(Looper.getMainLooper())
    private lateinit var column: LinearLayout
    private lateinit var gpuStatus: TextView
    private lateinit var reportBox: LinearLayout
    private lateinit var liveStatus: TextView
    private lateinit var testButton: Button
    private lateinit var idleBox: LinearLayout
    private lateinit var status: TextView
    private lateinit var choose: Button
    private lateinit var modelsBox: LinearLayout
    private var shownModels = ""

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
            "ошибки в выделенном или последнем предложении, «:)» — расставить смайлики, «↻» — переписать выделенное или весь текст в текущем " +
            "стиле, «✍» — дописать задачу, крайняя справа — стиль. Всё считается на устройстве.")
        column.addView(CheckBox(this).apply {
            text = "Дополнительный ряд кнопок клавиатуры (без него AI-функции недоступны)"
            isChecked = Prefs.extraRow(this@AiModelActivity)
            setOnCheckedChangeListener { _, on -> Prefs.setExtraRow(this@AiModelActivity, on) }
        })

        button("Промпты функций →") { startActivity(Intent(this, PromptsActivity::class.java)) }

        header("Модели")
        note("Можно добавить несколько моделей Gemma и переключаться между ними: работает отмеченная.")
        status = note("")
        modelsBox = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        column.addView(modelsBox)
        choose = button("Добавить модель (файл .litertlm)") {
            val intent = Intent(Intent.ACTION_OPEN_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE)
                .setType("*/*")
            runCatching { startActivityForResult(intent, REQUEST_MODEL) }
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

        header("Где считать")
        note("Если GPU или NPU не заведётся, модель сама пересчитается на CPU, а причина отказа появится ниже.")
        // Порядок на экране не совпадает с кодами в Prefs (NPU — 2, «Авто» — 3): «Авто» стоит рядом с CPU и GPU.
        val order = listOf(0, 1, Prefs.AI_AUTO, Prefs.AI_NPU)
        options(
            listOf(
                AiStyles.Option("CPU", "Работает везде, медленнее всего."),
                AiStyles.Option("GPU", "Быстрее, но работает не на всех устройствах."),
                AiStyles.Option("Автоматически выбирать между CPU и GPU",
                    "Первый запрос обрабатывается на CPU, поскольку GPU дольше загружается. Пока он считает, GPU " +
                        "грузится в фоне; последующие запросы обрабатываются на GPU."),
                AiStyles.Option("NPU", "Нейропроцессор MediaTek (например, POCO X6 Pro). Лучше всего модель .litertlm, " +
                    "скомпилированная заранее под ваш SoC; обычную модель приложение попробует скомпилировать на телефоне " +
                    "при первой загрузке (долго, не гарантировано). NPU сперва пробуется в отдельном процессе: " +
                    "если драйвер упадёт, клавиатура останется."),
            ),
            order.indexOf(Prefs.aiBackend(this)).coerceAtLeast(0),
        ) {
            Prefs.setAiBackend(this, order[it])
            AiFixer.unload()
            buildIdle()
        }
        gpuStatus = note("")

        // Что происходит сейчас: загрузка, компиляция, расчёт — с таймером; и итог последнего запроса.
        liveStatus = note("")
        testButton = button("Загрузить и проверить модель сейчас") {
            AiFixer.fix(this, "Привет, как дела?") { result ->
                val text = result.fold({ "Модель ответила: ${it.take(80)}" }, { "Не вышло: ${it.message?.lineSequence()?.firstOrNull().orEmpty().take(120)}" })
                Toast.makeText(this, text, Toast.LENGTH_LONG).show()
            }
        }

        // Отчёт об отказе NPU: появляется, когда проверка NPU не прошла (NpuCrashReport.save).
        reportBox = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; visibility = View.GONE }
        reportBox.addView(TextView(this).apply {
            text = "Отчёт об отказе NPU сохранён: в нём устройство, библиотеки и запись системы о падении. " +
                "Отправьте его, чтобы разобраться в причине."
            textSize = 14f
            setPadding(0, 0, 0, dp(6))
        })
        reportBox.addView(Button(this).apply {
            text = "Поделиться отчётом"
            setOnClickListener {
                val send = Intent(Intent.ACTION_SEND).setType("text/plain")
                    .putExtra(Intent.EXTRA_SUBJECT, "swipeglide: отчёт об отказе NPU")
                    .putExtra(Intent.EXTRA_TEXT, NpuCrashReport.read(this@AiModelActivity))
                runCatching { startActivity(Intent.createChooser(send, "Отправить отчёт")) }
            }
        })
        reportBox.addView(Button(this).apply {
            text = "Скопировать отчёт"
            setOnClickListener {
                val clipboard = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                clipboard.setPrimaryClip(ClipData.newPlainText("swipeglide NPU", NpuCrashReport.read(this@AiModelActivity)))
                Toast.makeText(this@AiModelActivity, "Отчёт скопирован", Toast.LENGTH_SHORT).show()
            }
        })
        column.addView(reportBox)

        header("Держать модель в памяти")
        note("Дольше — быстрее повторные запросы, но память занята.")
        idleBox = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        column.addView(idleBox)
        buildIdle()

        header("Попробовать")
        column.addView(EditText(this).apply {
            hint = "Напишите здесь и нажмите «→», «✓», «:)», «↻» или «✍»"
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or
                InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
            minLines = 3
        })

        setContentView(ScrollView(this).apply {
            fitsSystemWindows = true
            addView(column)
        })
    }

    /**
     * Выбор времени в памяти. Пока включён GPU или NPU, «1 мин» недоступна, а выбор хранится отдельно от CPU:
     * при возврате на CPU показывается то, что было выбрано на нём.
     */
    private fun buildIdle() {
        idleBox.removeAllViews()
        val gpu = Prefs.aiBackend(this) != 0
        val minutes = listOf(1, 5, 15)
        val current = if (gpu) Prefs.aiIdleGpuMinutes(this) else Prefs.aiIdleMinutes(this)
        val group = RadioGroup(this)
        minutes.forEach { value ->
            group.addView(RadioButton(this).apply {
                id = View.generateViewId()
                text = "$value мин"
                textSize = 15f
                isEnabled = !(gpu && value == 1)
                setPadding(dp(8), dp(8), 0, dp(8))
                setOnClickListener {
                    if (gpu) Prefs.setAiIdleGpuMinutes(this@AiModelActivity, value)
                    else Prefs.setAiIdleMinutes(this@AiModelActivity, value)
                }
            })
        }
        (group.getChildAt(minutes.indexOf(current).coerceAtLeast(0)) as RadioButton).let { group.check(it.id) }
        idleBox.addView(group)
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
        val mode = Prefs.aiBackend(this)
        val accel = Prefs.aiAccelStatus(this)
        val auto = mode == Prefs.AI_AUTO
        val label = if (mode == Prefs.AI_NPU) "NPU" else "GPU"
        val state = when {
            mode == 0 -> ""
            accel == "ok" -> if (auto) "Авто: сейчас считает GPU." else "$label работает."
            accel.isEmpty() ->
                if (auto) "Авто: первый запрос посчитается на CPU, GPU тем временем загрузится в фоне."
                else "$label включён: проверится при первом запросе к модели."
            else -> "$accel\nСчитаю на CPU."
        }
        gpuStatus.text = if (mode == Prefs.AI_NPU) "$state\n${NpuSupport.hints(this, ModelStore.name(this))}".trim() else state
        gpuStatus.visibility = if (gpuStatus.text.isEmpty()) View.GONE else View.VISIBLE
        reportBox.visibility = if (NpuCrashReport.exists(this)) View.VISIBLE else View.GONE
        val live = AiFixer.progress()
        liveStatus.text = live
        liveStatus.visibility = if (live.isEmpty()) View.GONE else View.VISIBLE
        testButton.isEnabled = !AiFixer.busy

        val models = ModelStore.list(this)
        val active = ModelStore.active(this)
        val statusText = when {
            ModelStore.copying -> "Копирую модель: ${ModelStore.progress}%"
            ModelStore.error != null -> "Ошибка: ${ModelStore.error}"
            models.isEmpty() ->
                "Не подключена. Скачайте, например, gemma-4-E2B-it.litertlm с huggingface.co/litert-community " +
                    "и добавьте файл. После копирования оригинал можно удалить."
            else -> ""
        }
        status.text = statusText
        status.visibility = if (statusText.isEmpty()) View.GONE else View.VISIBLE
        choose.isEnabled = !ModelStore.copying

        // Список пересобираем, только когда он изменился: иначе нажатия сбивались бы раз в полсекунды.
        val key = models.joinToString("|") { "${it.name}:${it.file.length()}" } + "#$active#${ModelStore.copying}"
        if (key == shownModels) return
        shownModels = key
        modelsBox.removeAllViews()
        for (model in models) {
            modelsBox.addView(LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                addView(RadioButton(this@AiModelActivity).apply {
                    text = "${model.name}\n${model.megabytes} МБ"
                    textSize = 15f
                    isChecked = model.name == active
                    isEnabled = !ModelStore.copying
                    setOnClickListener {
                        ModelStore.setActive(this@AiModelActivity, model.name)
                        update()
                    }
                }, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
                addView(Button(this@AiModelActivity).apply {
                    text = "Удалить"
                    isEnabled = !ModelStore.copying
                    setOnClickListener { confirmDelete(model.name) }
                })
            })
        }
    }

    private fun confirmDelete(name: String) {
        AlertDialog.Builder(this)
            .setMessage("Удалить модель «$name» из приложения?")
            .setPositiveButton("Удалить") { _, _ ->
                ModelStore.delete(this, name)
                update()
            }
            .setNegativeButton("Отмена", null)
            .show()
    }

    private companion object {
        const val REQUEST_MODEL = 1
    }
}
