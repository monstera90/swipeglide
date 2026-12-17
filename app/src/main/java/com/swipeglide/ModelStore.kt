package com.swipeglide
// Версия: 1.0 (17.12)

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import java.io.File

/**
 * Файл локальной модели. Пользователь скачивает её сам и выбирает на экране «Нейросеть»;
 * движку нужен обычный путь, поэтому файл копируется в личную папку приложения.
 */
object ModelStore {
    /** Идёт копирование; [progress] — проценты, [error] — чем кончилось прошлое. */
    @Volatile var copying = false
        private set
    @Volatile var progress = 0
        private set
    @Volatile var error: String? = null
        private set

    fun file(context: Context) = File(context.filesDir, "model.litertlm")

    fun name(context: Context): String =
        context.getSharedPreferences("swipeglide", Context.MODE_PRIVATE).getString("ai_model_name", null) ?: "модель"

    fun delete(context: Context) {
        AiFixer.unload()
        file(context).delete()
    }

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
                require(name.endsWith(".litertlm", ignoreCase = true)) { "нужен файл .litertlm, а выбран «$name»" }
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
                check(part.renameTo(file(app))) { "не удалось сохранить файл" }
                app.getSharedPreferences("swipeglide", Context.MODE_PRIVATE).edit().putString("ai_model_name", name).apply()
            }.onFailure {
                part.delete()
                error = it.message ?: it.javaClass.simpleName
            }
            copying = false
        }.start()
    }
}
