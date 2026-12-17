package com.swipeglide
// Версия: 1.2 (17.12)

import android.content.Context
import android.os.Handler
import android.os.Looper
import java.io.File
import java.util.concurrent.Executors

/**
 * Личный словарь: слова, которые пользователь набрал по буквам. Сам словарь и счётчики живут
 * в Rust (rust/src/dictionary.rs); здесь только файлы user_words_ru.txt и user_words_en.txt
 * во внутренней папке приложения. Всё чтение и запись идёт по очереди в одном фоновом потоке,
 * чтобы сохранение не тормозило набор и не перемешивалось с очисткой.
 */
object UserWords {
    // Код языка как в Rust (layout::Lang::code) и имя файла.
    private val files = listOf(0 to "user_words_ru.txt", 1 to "user_words_en.txt")

    private val io = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())

    /** Файлы уже поставлены в очередь на чтение в Rust (чтобы экран слов не читал пустой словарь). */
    @Volatile
    private var loadQueued = false

    /** Коды языков личного словаря. */
    val LANGS: List<Int> get() = files.map { it.first }

    /** То же число, что `MAX_USER_WORDS` в rust/src/dictionary.rs. */
    const val MAX_PER_LANG = 5000

    /** Выполнить [action] в главном потоке, когда файлы словаря уже прочитаны в Rust. */
    fun whenLoaded(context: Context, action: () -> Unit) {
        val dir = context.filesDir
        io.execute {
            if (!loadQueued) {
                loadQueued = true
                readFiles(dir)
            }
            main.post { action() }
        }
    }

    /** Заменить словарь языка целиком (синхронизация) и сохранить. */
    fun replace(context: Context, lang: Int, text: String) {
        Native.userDictLoad(lang, text)
        save(context)
    }

    /** Слово личного словаря и сколько раз оно набрано. */
    class Entry(val lang: Int, val word: String, val count: Int)

    /** Прочитать файлы в Rust (при старте сервиса). */
    fun load(context: Context) {
        loadQueued = true
        val dir = context.filesDir
        io.execute { readFiles(dir) }
    }

    private fun readFiles(dir: File) {
        for ((lang, name) in files) {
            runCatching {
                val f = File(dir, name)
                if (f.exists()) Native.userDictLoad(lang, f.readText(Charsets.UTF_8))
            }
        }
    }

    /**
     * Все личные слова (русские, потом English; внутри языка — чаще набираемые выше) для экрана слов.
     * Читается в фоновом потоке, `onResult` вызывается в главном. Если сервис клавиатуры в этом
     * процессе ещё не читал файлы, они читаются здесь — иначе пустой словарь затёр бы файл при удалении.
     */
    fun list(context: Context, onResult: (List<Entry>) -> Unit) {
        val dir = context.filesDir
        io.execute {
            if (!loadQueued) {
                loadQueued = true
                readFiles(dir)
            }
            val all = ArrayList<Entry>()
            for ((lang, _) in files) {
                val text = runCatching { Native.userDictText(lang) }.getOrNull().orEmpty()
                for (line in text.lineSequence()) {
                    val parts = line.split('\t')
                    val word = parts.getOrNull(0)?.trim().orEmpty()
                    if (word.isEmpty()) continue
                    all.add(Entry(lang, word, parts.getOrNull(1)?.trim()?.toIntOrNull() ?: 1))
                }
            }
            main.post { onResult(all) }
        }
    }

    /** Забыть одно слово: в памяти и в файле языка. */
    fun remove(context: Context, lang: Int, word: String) {
        io.execute {
            Native.userDictRemove(lang, word)
        }
        save(context)
    }

    /** Сохранить текущее состояние из Rust в файлы (после каждого нового запомненного слова). */
    fun save(context: Context) {
        val dir = context.filesDir
        io.execute {
            for ((lang, name) in files) {
                runCatching {
                    val text = Native.userDictText(lang).orEmpty()
                    val target = File(dir, name)
                    if (text.isEmpty()) {
                        target.delete()
                    } else {
                        val tmp = File(dir, "$name.tmp")
                        tmp.writeText(text, Charsets.UTF_8)
                        if (!tmp.renameTo(target)) {
                            target.delete()
                            tmp.renameTo(target)
                        }
                    }
                }
            }
        }
    }

    /** Забыть все личные слова: и в памяти, и в файлах. */
    fun clear(context: Context) {
        val dir = context.filesDir
        io.execute {
            Native.userDictClear()
            for ((_, name) in files) {
                runCatching { File(dir, name).delete() }
            }
        }
    }
}
