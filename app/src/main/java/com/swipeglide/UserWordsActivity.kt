package com.swipeglide
// Версия: 1.0 (15.12)

import android.app.Activity
import android.app.AlertDialog
import android.graphics.Typeface
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.BaseAdapter
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ListView
import android.widget.TextView

/**
 * Слова личного словаря: те, что пользователь набрал по буквам, и клавиатура их запомнила.
 * Открывается кнопкой «📖» в меню клавиатуры ([SwipeGlideService.openWords]). Слова показаны двумя
 * группами (русские и English), у каждого — сколько раз оно набрано. Нажатие на «✕» забывает слово,
 * кнопка внизу — все слова сразу (после подтверждения). Интерфейс строится в коде, без файлов разметки.
 */
class UserWordsActivity : Activity() {

    private val entries = ArrayList<UserWords.Entry>()
    private val rows = ArrayList<Row>()
    private val adapter = WordsAdapter()

    private lateinit var summary: TextView
    private lateinit var empty: TextView
    private lateinit var list: ListView
    private lateinit var clearButton: Button
    private var density = 1f

    /** Строка списка: заголовок языка или слово. */
    private sealed class Row {
        class Header(val title: String) : Row()
        class Word(val entry: UserWords.Entry) : Row()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        title = "Мои слова"
        density = resources.displayMetrics.density
        val pad = (16 * density).toInt()

        summary = TextView(this).apply {
            textSize = 14f
            setPadding(pad, pad, pad, pad / 2)
        }
        empty = TextView(this).apply {
            text = "Пока здесь пусто.\nСлова, которые вы наберёте по буквам, клавиатура запомнит и покажет здесь."
            textSize = 15f
            gravity = Gravity.CENTER
            setPadding(pad * 2, pad * 2, pad * 2, pad * 2)
            visibility = View.GONE
        }
        list = ListView(this).apply {
            adapter = this@UserWordsActivity.adapter
            divider = null
        }
        clearButton = Button(this).apply {
            text = "Очистить все"
            isEnabled = false
            setOnClickListener { this@UserWordsActivity.confirmClear() }
        }
        val column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            addView(summary)
            addView(empty)
            addView(list, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
            addView(
                clearButton,
                LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT,
                ).apply { setMargins(pad, pad / 2, pad, pad) },
            )
        }
        setContentView(column)
        refresh()
    }

    /** Слова могли добавиться, пока экран был свёрнут: читаем заново при каждом возврате. */
    override fun onResume() {
        super.onResume()
        reload()
    }

    private fun reload() {
        UserWords.list(applicationContext) { all ->
            if (isFinishing) return@list
            entries.clear()
            entries.addAll(all)
            refresh()
        }
    }

    /** Пересобрать строки списка и подписи по `entries`. */
    private fun refresh() {
        rows.clear()
        for ((lang, name) in LANGUAGES) {
            val words = entries.filter { it.lang == lang }
            if (words.isEmpty()) continue
            rows.add(Row.Header("$name — ${words.size}"))
            words.forEach { rows.add(Row.Word(it)) }
        }
        adapter.notifyDataSetChanged()
        val has = entries.isNotEmpty()
        summary.text = if (has) "Всего слов: ${entries.size}. «✕» — забыть слово." else ""
        summary.visibility = if (has) View.VISIBLE else View.GONE
        empty.visibility = if (has) View.GONE else View.VISIBLE
        list.visibility = if (has) View.VISIBLE else View.GONE
        clearButton.isEnabled = has
    }

    private fun removeWord(entry: UserWords.Entry) {
        UserWords.remove(applicationContext, entry.lang, entry.word)
        entries.remove(entry)
        refresh()
    }

    private fun confirmClear() {
        AlertDialog.Builder(this)
            .setMessage("Забыть все слова (${entries.size})? Это нельзя отменить.")
            .setPositiveButton("Очистить") { _, _ ->
                UserWords.clear(applicationContext)
                entries.clear()
                refresh()
            }
            .setNegativeButton("Отмена", null)
            .show()
    }

    private inner class WordsAdapter : BaseAdapter() {
        override fun getCount() = rows.size
        override fun getItem(position: Int): Any = rows[position]
        override fun getItemId(position: Int) = position.toLong()
        override fun getViewTypeCount() = 2
        override fun getItemViewType(position: Int) = if (rows[position] is Row.Header) 0 else 1
        override fun isEnabled(position: Int) = false

        override fun getView(position: Int, convertView: View?, parent: ViewGroup?): View {
            return when (val row = rows[position]) {
                is Row.Header -> headerView(convertView, row)
                is Row.Word -> wordView(convertView, row)
            }
        }

        private fun headerView(reuse: View?, row: Row.Header): View {
            val view = (reuse as? TextView) ?: TextView(this@UserWordsActivity).apply {
                textSize = 13f
                typeface = Typeface.DEFAULT_BOLD
                setPadding((16 * density).toInt(), (14 * density).toInt(), (16 * density).toInt(), (4 * density).toInt())
            }
            view.text = row.title
            return view
        }

        private fun wordView(reuse: View?, row: Row.Word): View {
            val line = (reuse as? LinearLayout) ?: buildWordLine()
            (line.getChildAt(0) as TextView).text = row.entry.word
            (line.getChildAt(1) as TextView).text = "×${row.entry.count}"
            line.getChildAt(2).setOnClickListener { removeWord(row.entry) }
            return line
        }

        private fun buildWordLine(): LinearLayout {
            val pad = (16 * density).toInt()
            val button = (48 * density).toInt()
            return LinearLayout(this@UserWordsActivity).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setPadding(pad, 0, pad / 2, 0)
                addView(
                    TextView(this@UserWordsActivity).apply { textSize = 18f },
                    LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f),
                )
                addView(TextView(this@UserWordsActivity).apply { textSize = 13f; alpha = 0.6f })
                addView(
                    TextView(this@UserWordsActivity).apply {
                        text = "✕"
                        textSize = 18f
                        gravity = Gravity.CENTER
                        contentDescription = "Забыть слово"
                    },
                    LinearLayout.LayoutParams(button, button),
                )
            }
        }
    }

    private companion object {
        /** Код языка как в Rust (`Lang::code`) и название группы. */
        val LANGUAGES = listOf(0 to "Русский", 1 to "English")
    }
}
