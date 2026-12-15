package com.swipeglide
// Версия: 1.2 (15.12)

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import android.graphics.RectF
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import android.text.TextUtils
import android.util.LruCache

/**
 * Содержимое карточек буфера обмена. Карточки (фон, касания, долгое нажатие) и их места считает Rust:
 * [Native.clipCard] отдаёт границы карточки записи, а здесь поверх фона рисуется то, что в записи —
 * несколько строк текста или миниатюра картинки с подписью. Рисуется только при открытой панели
 * ([Native.clipOpen]). Так же, но по карточкам панели шаблонов ([Native.tmplCard]), рисуются их тексты
 * ([drawTemplates]).
 */
class ClipboardPanel(context: Context) {

    private val density = context.resources.displayMetrics.density
    private val sp = density * context.resources.configuration.fontScale

    private val textPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply { textSize = 12f * sp }
    private val hintPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply { textSize = 11f * sp }
    private val barPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val bitmapPaint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)

    private val thumbs = LruCache<String, Bitmap>(ClipboardStore.MAX * 2)
    private val clipPath = Path()
    private val src = Rect()
    private val dst = RectF()
    private val cell = Rect()
    private val spaces = Regex("\\s+")

    fun draw(canvas: Canvas, store: ClipboardStore) {
        setInk()
        val entries = store.snapshot()
        if (entries.isEmpty()) {
            drawEmpty(canvas, templates = false)
            return
        }
        for (i in entries.indices) {
            if (!readBounds(i, templates = false)) continue
            val entry = entries[i]
            if (entry.isImage) drawImage(canvas, store, entry) else drawText(canvas, entry.text)
        }
    }

    /** Тексты шаблонов на карточках панели шаблонов (номер карточки — номер шаблона). */
    fun drawTemplates(canvas: Canvas, texts: List<String>) {
        setInk()
        if (texts.isEmpty()) {
            drawEmpty(canvas, templates = true)
            return
        }
        for (i in texts.indices) {
            if (!readBounds(i, templates = true)) continue
            drawText(canvas, texts[i])
        }
        drawScrollBar(canvas)
    }

    /** Полоса прокрутки у правого края панели шаблонов: видна, только когда шаблоны не помещаются. */
    private fun drawScrollBar(canvas: Canvas) {
        val total = Native.tmplScroll(1)
        val visible = Native.tmplScroll(2)
        if (total <= visible || visible <= 0) return
        val top = Native.tmplCard(-1, 1)
        val bottom = Native.tmplCard(-1, 3)
        val right = Native.tmplCard(-1, 2)
        if (top < 0 || bottom <= top) return
        val trackH = (bottom - top).toFloat()
        val barH = maxOf(trackH * visible / total, 24 * density)
        val first = Native.tmplScroll(0).coerceIn(0, total - visible)
        val barTop = top + (trackH - barH) * first / (total - visible)
        val barRight = right - 2 * density
        dst.set(barRight - 3 * density, barTop, barRight, barTop + barH)
        barPaint.color = hintPaint.color
        canvas.drawRoundRect(dst, 1.5f * density, 1.5f * density, barPaint)
    }

    private fun setInk() {
        val ink = Native.clipInk()
        textPaint.color = ink
        hintPaint.color = (ink and 0x00FFFFFF) or (0x99 shl 24)
    }

    /** Границы карточки `index` буфера обмена (или шаблона) в [cell]; `false` — карточки нет. */
    private fun readBounds(index: Int, templates: Boolean): Boolean {
        val left = bound(index, 0, templates)
        if (left < 0) return false
        cell.set(left, bound(index, 1, templates), bound(index, 2, templates), bound(index, 3, templates))
        return cell.width() > 0 && cell.height() > 0
    }

    private fun bound(index: Int, side: Int, templates: Boolean): Int =
        if (templates) Native.tmplCard(index, side) else Native.clipCard(index, side)

    private fun drawText(canvas: Canvas, source: String?) {
        val text = (source ?: return).take(PREVIEW_CHARS).replace(spaces, " ").trim()
        if (text.isEmpty()) return
        val padX = (8 * density).toInt()
        val padY = (3 * density).toInt()
        val width = cell.width() - padX * 2
        val height = cell.height() - padY * 2
        if (width <= 0 || height <= 0) return
        val lines = maxOf(1, (height / textPaint.fontSpacing).toInt())
        val layout = StaticLayout.Builder.obtain(text, 0, text.length, textPaint, width)
            .setMaxLines(lines)
            .setEllipsize(TextUtils.TruncateAt.END)
            .setAlignment(Layout.Alignment.ALIGN_NORMAL)
            .build()
        canvas.save()
        canvas.clipRect(cell.left + padX, cell.top + padY, cell.right - padX, cell.bottom - padY)
        canvas.translate(
            (cell.left + padX).toFloat(),
            cell.top + padY + maxOf(0f, (height - layout.height) / 2f),
        )
        layout.draw(canvas)
        canvas.restore()
    }

    private fun drawImage(canvas: Canvas, store: ClipboardStore, entry: ClipEntry) {
        val pad = (4 * density).toInt()
        val side = minOf(cell.height() - pad * 2, cell.width() / 2)
        if (side <= 0) return
        val left = cell.left + pad
        val top = cell.top + (cell.height() - side) / 2
        val bitmap = thumbnail(store, entry, side)
        if (bitmap != null) {
            // Квадрат из середины картинки с закруглёнными углами.
            val s = minOf(bitmap.width, bitmap.height)
            src.set((bitmap.width - s) / 2, (bitmap.height - s) / 2, (bitmap.width + s) / 2, (bitmap.height + s) / 2)
            dst.set(left.toFloat(), top.toFloat(), (left + side).toFloat(), (top + side).toFloat())
            clipPath.reset()
            clipPath.addRoundRect(dst, 4 * density, 4 * density, Path.Direction.CW)
            canvas.save()
            canvas.clipPath(clipPath)
            canvas.drawBitmap(bitmap, src, dst, bitmapPaint)
            canvas.restore()
        }
        // Подпись правее миниатюры: что это и какого размера.
        val textLeft = left + side + (8 * density).toInt()
        val avail = (cell.right - textLeft - 6 * density).toInt()
        if (avail <= 0) return
        val title = TextUtils.ellipsize("Картинка", textPaint, avail.toFloat(), TextUtils.TruncateAt.END).toString()
        val size = TextUtils.ellipsize("${entry.width}×${entry.height}", hintPaint, avail.toFloat(), TextUtils.TruncateAt.END).toString()
        val titleH = textPaint.fontSpacing
        val sizeH = hintPaint.fontSpacing
        var y = cell.centerY() - (titleH + sizeH) / 2f
        canvas.drawText(title, textLeft.toFloat(), y - textPaint.ascent(), textPaint)
        y += titleH
        canvas.drawText(size, textLeft.toFloat(), y - hintPaint.ascent(), hintPaint)
    }

    /** Миниатюра картинки под сторону `side` px (в кэше; читается с запасом по размеру). */
    private fun thumbnail(store: ClipboardStore, entry: ClipEntry, side: Int): Bitmap? {
        val key = "${entry.id}:$side"
        thumbs.get(key)?.let { return it }
        val file = store.fileOf(entry)
        if (!file.isFile) return null
        val bitmap = runCatching {
            var sample = 1
            while (minOf(entry.width, entry.height) / (sample * 2) >= side) sample *= 2
            val opts = BitmapFactory.Options().apply { inSampleSize = sample }
            BitmapFactory.decodeFile(file.path, opts)
        }.getOrNull() ?: return null
        thumbs.put(key, bitmap)
        return bitmap
    }

    /** Буфер (или список шаблонов) пуст: подсказка по центру области панели. */
    private fun drawEmpty(canvas: Canvas, templates: Boolean) {
        val left = bound(-1, 0, templates)
        if (left < 0) return
        val top = bound(-1, 1, templates)
        val right = bound(-1, 2, templates)
        val bottom = bound(-1, 3, templates)
        val pad = (12 * density).toInt()
        val width = right - left - pad * 2
        if (width <= 0) return
        val text = if (templates) {
            "Здесь будут ваши шаблоны сообщений (до ${TemplateStore.MAX}).\n" +
                "Нажать — вставить, удержать — изменить.\n" +
                "Кнопка «＋» слева — добавить шаблон."
        } else {
            "Здесь будут последние ${ClipboardStore.MAX} скопированных текстов и картинок.\n" +
                "Нажать — вставить, удержать — удалить."
        }
        val layout = StaticLayout.Builder.obtain(text, 0, text.length, hintPaint, width)
            .setAlignment(Layout.Alignment.ALIGN_CENTER)
            .build()
        canvas.save()
        canvas.translate((left + pad).toFloat(), top + maxOf(0f, (bottom - top - layout.height) / 2f))
        layout.draw(canvas)
        canvas.restore()
    }

    private companion object {
        /** Сколько первых символов текста записи идёт в предпросмотр. */
        const val PREVIEW_CHARS = 200
    }
}
