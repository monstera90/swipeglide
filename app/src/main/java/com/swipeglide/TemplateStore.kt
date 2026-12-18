package com.swipeglide
// Версия: 1.3 (18.12)

import android.content.Context
import org.json.JSONArray
import java.io.File

/**
 * Шаблоны сообщений: до [MAX] текстов, которые пользователь сам добавляет и вставляет в одно нажатие.
 * Лежат в приватной папке приложения одним файлом `templates.json` (массив строк, порядок — как добавлены).
 *
 * Хранилищем пользуются сервис клавиатуры и меню шаблонов (один процесс, но разные объекты), поэтому каждый вызов читает файл заново: он маленький, а рассинхрона нет.
 */
class TemplateStore(context: Context) {

    private val file = File(context.applicationContext.filesDir, FILE)

    /** Все шаблоны по порядку (не больше [MAX]). */
    @Synchronized
    fun snapshot(): List<String> {
        if (!file.isFile) return emptyList()
        return runCatching {
            val arr = JSONArray(file.readText())
            val out = ArrayList<String>()
            for (i in 0 until arr.length()) {
                val text = arr.optString(i, "")
                if (text.isNotBlank()) out.add(text)
                if (out.size >= MAX) break
            }
            out
        }.getOrDefault(emptyList())
    }

    @Synchronized
    fun size(): Int = snapshot().size

    @Synchronized
    fun get(index: Int): String? = snapshot().getOrNull(index)

    /** Добавить шаблон в конец. `false` — пустой, слишком длинный или уже [MAX] шаблонов. */
    @Synchronized
    fun add(text: String): Boolean {
        if (text.isBlank() || text.length > MAX_TEXT) return false
        val all = ArrayList(snapshot())
        if (all.size >= MAX) return false
        all.add(text)
        return save(all)
    }

    /** Заменить текст шаблона №[index]. `false` — нет такого шаблона, текст пустой или слишком длинный. */
    @Synchronized
    fun update(index: Int, text: String): Boolean {
        if (text.isBlank() || text.length > MAX_TEXT) return false
        val all = ArrayList(snapshot())
        if (index !in all.indices) return false
        all[index] = text
        return save(all)
    }

    /** Убрать шаблон №[index]. */
    @Synchronized
    fun remove(index: Int): Boolean {
        val all = ArrayList(snapshot())
        if (index !in all.indices) return false
        all.removeAt(index)
        return save(all)
    }

    /** Заменить весь список (синхронизация). Лишнее сверх [MAX] не берётся. */
    @Synchronized
    fun replaceAll(all: List<String>): Boolean = save(all.take(MAX))

    private fun save(all: List<String>): Boolean = runCatching {
        file.parentFile?.mkdirs()
        val arr = JSONArray()
        for (t in all) arr.put(t)
        // Сначала во временный файл: оборванная запись не испортит прежний список.
        val tmp = File(file.parentFile, "$FILE.tmp")
        tmp.writeText(arr.toString())
        if (!tmp.renameTo(file)) {
            file.delete()
            tmp.renameTo(file)
        }
        true
    }.getOrDefault(false)

    companion object {
        /** Сколько шаблонов можно сохранить (то же число, что `TEMPLATE_MAX` в Rust); в панели они прокручиваются. */
        const val MAX = 30

        /** Длиннее этого новый или изменённый шаблон не берём (уже сохранённые длинные остаются как есть). */
        const val MAX_TEXT = 100

        private const val FILE = "templates.json"
    }
}
