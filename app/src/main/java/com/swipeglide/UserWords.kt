package com.swipeglide
// Версия: 1.0 (14.12)

import android.content.Context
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

    /** Прочитать файлы в Rust (при старте сервиса). */
    fun load(context: Context) {
        val dir = context.filesDir
        io.execute {
            for ((lang, name) in files) {
                runCatching {
                    val f = File(dir, name)
                    if (f.exists()) Native.userDictLoad(lang, f.readText(Charsets.UTF_8))
                }
            }
        }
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
