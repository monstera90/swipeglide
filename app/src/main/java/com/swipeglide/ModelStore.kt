package com.swipeglide
// Версия: 1.1 (17.12)

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import java.io.File

/**
 * Файлы локальных моделей. Пользователь скачивает их сам и добавляет на экране «Нейросеть»;
 * движку нужен обычный путь, поэтому файл копируется в личную папку приложения (`models/`).
 * Моделей может быть несколько: работает та, что выбрана ([active]); имя модели — имя её файла.
 */
object ModelStore {
    /** Идёт копирование; [progress] — проценты, [error] — чем кончилось прошлое. */
    @Volatile var copying = false
        private set
    @Volatile var progress = 0
        private set
    @Volatile var error: String? = null
        private set

    /** Модель на диске: [name] — имя файла, оно же название. */
    class Model(val name: String, val file: File) {
        val megabytes: Long get() = file.length() / 1_000_000
    }

    private const val PREFS = "swipeglide"
    private const val KEY_ACTIVE = "ai_model_active"
    private const val KEY_LEGACY_NAME = "ai_model_name"
    private const val EXTENSION = ".litertlm"

    private fun prefs(context: Context) = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    private fun dir(context: Context) = File(context.filesDir, "models").also { it.mkdirs() }

    /** Одна модель из прежних версий лежала в `model.litertlm`: переносим её в общую папку. */
    @Synchronized
    private fun migrate(context: Context) {
        val legacy = File(context.filesDir, "model.litertlm")
        if (!legacy.isFile) return
        val name = prefs(context).getString(KEY_LEGACY_NAME, null)
            ?.let(::safeName)?.takeIf { it.endsWith(EXTENSION, ignoreCase = true) } ?: "model$EXTENSION"
        val target = File(dir(context), name)
        if (target.exists() || !legacy.renameTo(target)) {
            if (target.exists()) legacy.delete()
        }
        if (prefs(context).getString(KEY_ACTIVE, null) == null && target.isFile) {
            prefs(context).edit().putString(KEY_ACTIVE, name).apply()
        }
    }

    private fun safeName(name: String) = name.substringAfterLast('/').substringAfterLast('\\').trim()

    /** Все модели в приложении, по алфавиту. */
    fun list(context: Context): List<Model> {
        migrate(context)
        return dir(context).listFiles { f -> f.isFile && f.name.endsWith(EXTENSION, ignoreCase = true) }
            .orEmpty()
            .sortedBy { it.name.lowercase() }
            .map { Model(it.name, it) }
    }

    /** Имя выбранной модели; если выбранной нет (удалили), берётся первая. `null` — моделей нет. */
    fun active(context: Context): String? {
        val models = list(context)
        val saved = prefs(context).getString(KEY_ACTIVE, null)
        return models.firstOrNull { it.name == saved }?.name ?: models.firstOrNull()?.name
    }

    /** Файл выбранной модели. Если моделей нет, возвращается несуществующий файл (`isFile` ложно). */
    fun file(context: Context): File =
        active(context)?.let { File(dir(context), it) } ?: File(dir(context), "none$EXTENSION")

    /** Имя выбранной модели: по нему узнаётся семейство (gemma3 / gemma4). */
    fun name(context: Context): String = active(context) ?: "модель"

    /** Выбрать модель [name]: следующий запрос загрузит её. */
    fun setActive(context: Context, name: String) {
        if (name == active(context)) return
        if (list(context).none { it.name == name }) return
        prefs(context).edit().putString(KEY_ACTIVE, name).apply()
        AiFixer.unload()
    }

    /** Удалить модель [name]; если она была выбрана, выбирается другая из оставшихся. */
    fun delete(context: Context, name: String) {
        AiFixer.unload()
        File(dir(context), safeName(name)).delete()
        if (prefs(context).getString(KEY_ACTIVE, null) == name) {
            prefs(context).edit().remove(KEY_ACTIVE).apply()
        }
    }

    /** Скопировать модель из [uri] в приложение и выбрать её. Модель с тем же именем заменяется. */
    fun import(context: Context, uri: Uri) {
        if (copying) return
        val app = context.applicationContext
        copying = true
        progress = 0
        error = null
        Thread {
            val part = File(app.filesDir, "model.part")
            runCatching {
                var name = ""
                var size = 0L
                app.contentResolver.query(uri, null, null, null, null)?.use { c ->
                    if (c.moveToFirst()) {
                        name = c.getString(c.getColumnIndexOrThrow(OpenableColumns.DISPLAY_NAME)) ?: ""
                        size = c.getLong(c.getColumnIndexOrThrow(OpenableColumns.SIZE))
                    }
                }
                name = safeName(name)
                require(name.endsWith(EXTENSION, ignoreCase = true)) { "нужен файл .litertlm, а выбран «$name»" }
                part.delete()
                require(size < app.filesDir.usableSpace) { "не хватает свободного места" }
                val input = requireNotNull(app.contentResolver.openInputStream(uri)) { "файл не открывается" }
                input.use { from ->
                    part.outputStream().use { to ->
                        val buffer = ByteArray(1 shl 20)
                        var done = 0L
                        while (true) {
                            val n = from.read(buffer)
                            if (n < 0) break
                            to.write(buffer, 0, n)
                            done += n
                            if (size > 0) progress = (done * 100 / size).toInt()
                        }
                    }
                }
                AiFixer.unload()
                migrate(app)
                val target = File(dir(app), name)
                target.delete()
                check(part.renameTo(target)) { "не удалось сохранить файл" }
                app.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString(KEY_ACTIVE, name).apply()
            }.onFailure {
                part.delete()
                error = it.message ?: it.javaClass.simpleName
            }
            copying = false
        }.start()
    }
}
