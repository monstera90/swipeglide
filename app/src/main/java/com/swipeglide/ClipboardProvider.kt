package com.swipeglide
// Версия: 1.0 (15.12)

import android.content.ContentProvider
import android.content.ContentValues
import android.database.Cursor
import android.database.MatrixCursor
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.OpenableColumns
import java.io.File
import java.io.FileNotFoundException

/**
 * Отдаёт приложениям картинки из буфера клавиатуры. Нужен, чтобы вставить картинку в поле ввода
 * (InputConnection.commitContent берёт content-адрес) и чтобы положить её обратно в системный
 * буфер. Снаружи провайдер закрыт: чтение выдаётся временным разрешением на конкретный адрес.
 */
class ClipboardProvider : ContentProvider() {

    override fun onCreate(): Boolean = true

    override fun getType(uri: Uri): String? {
        val name = uri.lastPathSegment ?: return null
        if (!NAME.matches(name)) return null
        return ClipboardStore.mimeOfExtension(name.substringAfterLast('.'))
    }

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        val file = fileOf(uri) ?: throw FileNotFoundException(uri.toString())
        return ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
    }

    override fun query(
        uri: Uri,
        projection: Array<out String>?,
        selection: String?,
        selectionArgs: Array<out String>?,
        sortOrder: String?,
    ): Cursor? {
        val file = fileOf(uri) ?: return null
        val columns: Array<String> =
            projection?.toList()?.toTypedArray() ?: arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE)
        val cursor = MatrixCursor(columns)
        val row = arrayOfNulls<Any>(columns.size)
        for (i in columns.indices) {
            row[i] = when (columns[i]) {
                OpenableColumns.DISPLAY_NAME -> file.name
                OpenableColumns.SIZE -> file.length()
                else -> null
            }
        }
        cursor.addRow(row)
        return cursor
    }

    override fun insert(uri: Uri, values: ContentValues?): Uri? = null

    override fun delete(uri: Uri, selection: String?, selectionArgs: Array<out String>?): Int = 0

    override fun update(uri: Uri, values: ContentValues?, selection: String?, selectionArgs: Array<out String>?): Int = 0

    /** Файл картинки по адресу; только свои имена `img_<номер>.<расширение>`, никаких путей. */
    private fun fileOf(uri: Uri): File? {
        val name = uri.lastPathSegment ?: return null
        if (!NAME.matches(name)) return null
        val base = context?.filesDir ?: return null
        val file = File(File(base, ClipboardStore.DIR), name)
        return if (file.isFile) file else null
    }

    companion object {
        const val AUTHORITY = "com.swipeglide.clipboard"
        private val NAME = Regex("img_\\d+\\.(png|jpg|gif|webp)")

        /** Адрес картинки буфера по имени её файла. */
        fun uriFor(fileName: String): Uri = Uri.parse("content://$AUTHORITY/$fileName")
    }
}
