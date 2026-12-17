package com.swipeglide
// Версия: 1.0 (17.12)

import android.app.Activity
import android.os.Bundle
import android.text.InputType
import android.widget.Button
import android.widget.CheckBox
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

/** Настройка синхронизации между устройствами ([SyncManager]). Интерфейс строится в коде. */
class SyncActivity : Activity() {

    private lateinit var repo: EditText
    private lateinit var token: EditText
    private lateinit var auto: CheckBox

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val config = SyncManager.config(this)
        val pad = (16 * resources.displayMetrics.density).toInt()
        val intro = TextView(this).apply {
            text = "Синхронизируются личные слова, шаблоны, промпты и часть настроек. " +
                "Буфер обмена не передаётся.\n\n" +
                "Нужен отдельный приватный репозиторий GitHub и fine-grained токен только для него " +
                "с правом Contents: Read and write. Введите одно и то же на обоих устройствах."
        }
        repo = EditText(this).apply {
            hint = "владелец/репозиторий"
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
            setText(config.repo)
        }
        token = EditText(this).apply {
            hint = "Токен GitHub"
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
            setText(config.token)
        }
        auto = CheckBox(this).apply {
            text = "Синхронизировать автоматически"
            isChecked = config.auto
        }
        val status = TextView(this).apply { text = SyncManager.lastStatus(this@SyncActivity) }
        val button = Button(this).apply {
            text = "Сохранить и синхронизировать"
            setOnClickListener {
                this@SyncActivity.save()
                status.text = "Синхронизирую…"
                SyncManager.run(this@SyncActivity) { status.text = it }
            }
        }
        val column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(pad, pad, pad, pad)
            for (view in listOf(intro, repo, token, auto, button, status)) addView(view)
        }
        setContentView(ScrollView(this).apply {
            fitsSystemWindows = true
            addView(column)
        })
    }

    override fun onPause() {
        save()
        super.onPause()
    }

    private fun save() {
        SyncManager.setConfig(this, repo.text.toString(), token.text.toString(), auto.isChecked)
    }
}
