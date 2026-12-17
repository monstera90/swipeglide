package com.swipeglide
// Версия: 1.1 (17.12)

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.widget.Button
import android.widget.CheckBox
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

/** Экран «Нейросеть»: выбрать скачанный файл модели, удалить его, включить GPU. */
class AiModelActivity : Activity() {

    private val handler = Handler(Looper.getMainLooper())
    private lateinit var status: TextView
    private lateinit var choose: Button
    private lateinit var remove: Button

    private val refresh = object : Runnable {
        override fun run() {
            update()
            handler.postDelayed(this, 500)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val pad = (16 * resources.displayMetrics.density).toInt()
        val column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(pad, pad, pad, pad)
        }
        column.addView(TextView(this).apply {
            textSize = 16f
            text = "Скачайте модель в формате .litertlm (например, gemma-4-E2B-it с huggingface.co/litert-community) " +
                "и выберите файл. Он скопируется в приложение, после этого скачанный оригинал можно удалить.\n\n" +
                "Удерживайте точку: исправится выделенный текст или последнее предложение. " +
                "Удерживайте запятую: нейросеть допишет текст. Всё считается на устройстве."
        })
        status = TextView(this).apply { setPadding(0, pad, 0, pad) }
        column.addView(status)
        choose = Button(this).apply {
            text = "Выбрать файл модели"
            setOnClickListener {
                val intent = Intent(Intent.ACTION_OPEN_DOCUMENT)
                    .addCategory(Intent.CATEGORY_OPENABLE)
                    .setType("*/*")
                runCatching { startActivityForResult(intent, REQUEST_MODEL) }
            }
        }
        column.addView(choose)
        remove = Button(this).apply {
            text = "Удалить модель из приложения"
            setOnClickListener {
                ModelStore.delete(this@AiModelActivity)
                update()
            }
        }
        column.addView(remove)
        column.addView(CheckBox(this).apply {
            text = "Считать на GPU (быстрее, но работает не на всех устройствах)"
            isChecked = Prefs.aiGpu(this@AiModelActivity)
            setOnCheckedChangeListener { _, on ->
                Prefs.setAiGpu(this@AiModelActivity, on)
                AiFixer.unload()
            }
        })
        setContentView(ScrollView(this).apply {
            fitsSystemWindows = true
            addView(column)
        })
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
            "Модель не подключена."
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
