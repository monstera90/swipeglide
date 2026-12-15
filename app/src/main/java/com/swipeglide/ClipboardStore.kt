package com.swipeglide
// Версия: 1.0 (15.12)

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.InputStream
import java.security.MessageDigest

/**
 * Одна запись буфера обмена: либо текст ([text]), либо картинка ([file] — имя файла в папке буфера).
 * [id] растёт с каждой новой записью и нужен для кэша миниатюр.
 */
class ClipEntry(
    val id: Long,
    val text: String?,
    val file: String?,
    val mime: String?,
    val width: Int,
    val height: Int,
    val hash: String,
) {
    val isImage: Boolean get() = file != null
}

/**
 * Буфер обмена клавиатуры: последние [MAX] записей (текст и картинки), самая новая первой.
 * Лежит в приватной папке приложения: индекс — `index.json`, картинки — файлы `img_<id>.<расширение>`.
 * Повторная запись того же текста или той же картинки не плодит дубликатов, а поднимает её наверх.
 * Все методы можно вызывать из любого потока; о том, что буфер изменился, сообщает вызывающий.
 */
class ClipboardStore(context: Context) {

    private val dir = File(context.applicationContext.filesDir, DIR)
    private val indexFile = File(dir, INDEX)
    private val entries = ArrayList<ClipEntry>()
    private var nextId = 1L

    @Synchronized
    fun size(): Int = entries.size

    @Synchronized
    fun get(index: Int): ClipEntry? = entries.getOrNull(index)

    /** Копия списка (новые первыми): по ней рисуют карточки, пока буфер может меняться из другого потока. */
    @Synchronized
    fun snapshot(): List<ClipEntry> = ArrayList(entries)

    /** Файл картинки записи. */
    fun fileOf(entry: ClipEntry): File = File(dir, entry.file ?: "")

    /** Прочитать сохранённый буфер с диска (при старте сервиса). */
    @Synchronized
    fun load() {
        entries.clear()
        runCatching {
            if (indexFile.isFile) {
                val arr = JSONArray(indexFile.readText())
                for (i in 0 until arr.length()) {
                    val o = arr.getJSONObject(i)
                    val file = if (o.has("file")) o.getString("file") else null
                    if (file != null && !File(dir, file).isFile) continue
                    entries.add(
                        ClipEntry(
                            id = o.getLong("id"),
                            text = if (o.has("text")) o.getString("text") else null,
                            file = file,
                            mime = if (o.has("mime")) o.getString("mime") else null,
                            width = o.optInt("w"),
                            height = o.optInt("h"),
                            hash = o.optString("hash"),
                        ),
                    )
                    if (entries.size >= MAX) break
                }
            }
        }
        nextId = (entries.maxOfOrNull { it.id } ?: 0L) + 1
        // Файлы, которых нет в индексе (оборванная запись), не копим.
        val known = entries.mapNotNull { it.file }.toSet()
        dir.listFiles()?.forEach { f ->
            if (f.name != INDEX && f.name !in known) f.delete()
        }
    }

    /** Добавить текст. `false` — не добавлен (пустой, слишком длинный или уже самый новый). */
    @Synchronized
    fun addText(text: String): Boolean {
        if (text.isBlank() || text.length > MAX_TEXT) return false
        val same = entries.indexOfFirst { it.text == text }
        if (same == 0) return false
        if (same > 0) entries.removeAt(same)
        entries.add(0, ClipEntry(nextId++, text, null, null, 0, 0, ""))
        trimAndSave()
        return true
    }

    /**
     * Добавить картинку из байтов файла. Форматы PNG, JPEG, GIF и WebP хранятся как есть,
     * остальные (BMP, HEIC и т. п.) переводятся в PNG. `false` — не картинка или уже самая новая.
     */
    @Synchronized
    fun addImage(bytes: ByteArray, mime: String): Boolean {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return false
        var data = bytes
        var type = mime.lowercase()
        var ext = EXTENSIONS[type]
        if (ext == null) {
            val bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.size) ?: return false
            val out = ByteArrayOutputStream()
            bitmap.compress(Bitmap.CompressFormat.PNG, 100, out)
            bitmap.recycle()
            data = out.toByteArray()
            type = "image/png"
            ext = "png"
        }
        val hash = sha1(data)
        val same = entries.indexOfFirst { it.hash == hash }
        if (same == 0) return false
        if (same > 0) {
            // Та же картинка уже есть: файл остаётся, запись поднимается наверх.
            val moved = entries.removeAt(same)
            entries.add(0, moved)
            save()
            return true
        }
        val id = nextId++
        val name = "img_$id.$ext"
        dir.mkdirs()
        File(dir, name).writeBytes(data)
        entries.add(0, ClipEntry(id, null, name, type, bounds.outWidth, bounds.outHeight, hash))
        trimAndSave()
        return true
    }

    /** Убрать запись №[index] (0 — самая новая). */
    @Synchronized
    fun remove(index: Int) {
        if (index !in entries.indices) return
        val gone = entries.removeAt(index)
        gone.file?.let { File(dir, it).delete() }
        save()
    }

    /** Убрать все записи. */
    @Synchronized
    fun clear() {
        entries.clear()
        dir.listFiles()?.forEach { it.delete() }
    }

    private fun trimAndSave() {
        while (entries.size > MAX) {
            val gone = entries.removeAt(entries.size - 1)
            gone.file?.let { File(dir, it).delete() }
        }
        save()
    }

    private fun save() {
        runCatching {
            dir.mkdirs()
            val arr = JSONArray()
            for (e in entries) {
                val o = JSONObject()
                o.put("id", e.id)
                e.text?.let { o.put("text", it) }
                e.file?.let { o.put("file", it) }
                e.mime?.let { o.put("mime", it) }
                o.put("w", e.width)
                o.put("h", e.height)
                o.put("hash", e.hash)
                arr.put(o)
            }
            // Сначала во временный файл: оборванная запись не испортит прежний индекс.
            val tmp = File(dir, "$INDEX.tmp")
            tmp.writeText(arr.toString())
            if (!tmp.renameTo(indexFile)) {
                indexFile.delete()
                tmp.renameTo(indexFile)
            }
        }
    }

    private fun sha1(data: ByteArray): String =
        MessageDigest.getInstance("SHA-1").digest(data).joinToString("") { "%02x".format(it) }

    companion object {
        /** Сколько последних записей помнит буфер (то же число, что `CLIP_MAX` в Rust). */
        const val MAX = 10
        const val DIR = "clipboard"
        private const val INDEX = "index.json"

        /** Длиннее этого текст в буфер не берём: вставка обрезанного текста была бы неприятным сюрпризом. */
        private const val MAX_TEXT = 50_000

        /** Картинки больше этого размера (байт) в буфер не берём. */
        private const val MAX_IMAGE_BYTES = 10 * 1024 * 1024

        private val EXTENSIONS = mapOf(
            "image/png" to "png",
            "image/jpeg" to "jpg",
            "image/jpg" to "jpg",
            "image/gif" to "gif",
            "image/webp" to "webp",
        )

        /** Тип по расширению файла картинки (для [ClipboardProvider]). */
        fun mimeOfExtension(ext: String): String? = when (ext.lowercase()) {
            "png" -> "image/png"
            "jpg" -> "image/jpeg"
            "gif" -> "image/gif"
            "webp" -> "image/webp"
            else -> null
        }

        /** Прочитать поток целиком, но не больше [MAX_IMAGE_BYTES]; `null` — больше. */
        fun readLimited(input: InputStream): ByteArray? {
            val out = ByteArrayOutputStream()
            val buffer = ByteArray(16 * 1024)
            var total = 0
            while (true) {
                val n = input.read(buffer)
                if (n < 0) break
                total += n
                if (total > MAX_IMAGE_BYTES) return null
                out.write(buffer, 0, n)
            }
            return out.toByteArray()
        }
    }
}
