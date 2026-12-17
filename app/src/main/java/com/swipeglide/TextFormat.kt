package com.swipeglide

import android.content.pm.PackageManager
import android.graphics.Typeface
import android.os.Build
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.style.CharacterStyle
import android.text.style.StrikethroughSpan
import android.text.style.StyleSpan
import android.text.style.UnderlineSpan
import android.view.inputmethod.ExtractedTextRequest
import android.view.inputmethod.InputConnection

/**
 * Жирный (1), курсив (2), подчёркнутый (4), зачёркнутый (8).
 * Telegram, Viber, WhatsApp понимают значки вокруг текста; подчёркивания у них нет,
 * поэтому оно рисуется знаком U+0332. Остальным полям (документы) отдаётся оформленный текст.
 */
class TextFormat {
    var mask = 0
    var packageName = ""

    /** Приложение собрано на коде Telegram (клиенты-форки с другим именем пакета), см. [isTelegramBased]. */
    var telegramBased = false

    private val telegram get() = telegramBased ||
        packageName.startsWith("org.telegram") ||
        packageName.startsWith("org.thunderdog") ||
        packageName.contains("telegram", ignoreCase = true)
    private val markup get() = telegram || packageName.startsWith("com.viber") ||
        packageName.startsWith("com.whatsapp")

    private fun marker(bit: Int) = when (bit) {
        1 -> if (telegram) "**" else "*"
        2 -> if (telegram) "__" else "_"
        8 -> if (telegram) "~~" else "~"
        else -> ""
    }

    private fun opening(m: Int) = marker(m and 1) + marker(m and 2) + marker(m and 8)
    private fun closing(m: Int) = marker(m and 8) + marker(m and 2) + marker(m and 1)

    private fun underline(text: String) =
        text.map { if (it.isWhitespace() || it.isSurrogate()) "$it" else "$it\u0332" }.joinToString("")

    // Курсор стоит перед закрывающими значками: переносим его за них.
    private fun leave(connection: InputConnection) {
        val end = closing(mask)
        if (end.isEmpty() || connection.getTextAfterCursor(end.length, 0)?.toString() != end) return
        connection.deleteSurroundingText(0, end.length)
        connection.commitText(end, 1)
    }

    fun commit(connection: InputConnection, text: String) {
        if (mask == 0) {
            connection.commitText(text, 1)
            return
        }
        if (!markup) {
            connection.commitText(styled(text, mask), 1)
            return
        }
        val word = text.trimStart()
        val space = text.substring(0, text.length - word.length)
        connection.beginBatchEdit()
        if (space.isNotEmpty()) {
            leave(connection)
            connection.commitText(space, 1)
        }
        if (word.isNotEmpty()) {
            val body = if (mask and 4 != 0) underline(word) else word
            val end = closing(mask)
            if (end.isEmpty() || connection.getTextAfterCursor(end.length, 0)?.toString() == end) {
                connection.commitText(body, 1)
            } else {
                connection.commitText(opening(mask) + body, 1)
                // 0 — курсор остаётся перед вставленным, то есть внутри значков.
                connection.commitText(end, 0)
            }
        }
        connection.endBatchEdit()
    }

    fun toggle(connection: InputConnection, bit: Int) {
        val selected = connection.getSelectedText(InputConnection.GET_TEXT_WITH_STYLES)
        if (selected.isNullOrEmpty()) {
            if (markup) leave(connection)
            mask = mask xor bit
            return
        }
        // Есть выделение: оформляется только оно, режим набора не меняется.
        val result: CharSequence = if (!markup) {
            restyle(selected, bit)
        } else {
            val text = selected.toString()
            val mark = marker(bit)
            when {
                bit == 4 && '\u0332' in text -> text.replace("\u0332", "")
                bit == 4 -> underline(text)
                text.length >= 2 * mark.length && text.startsWith(mark) && text.endsWith(mark) ->
                    text.substring(mark.length, text.length - mark.length)
                else -> {
                    val core = text.trim()
                    text.replace(core, "$mark$core$mark")
                }
            }
        }
        val info = connection.getExtractedText(ExtractedTextRequest(), 0)
        connection.beginBatchEdit()
        connection.commitText(result, 1)
        // Выделение сохраняется, чтобы добавить ещё одно оформление.
        if (info != null) {
            val start = info.startOffset + minOf(info.selectionStart, info.selectionEnd)
            connection.setSelection(start, start + result.length)
        }
        connection.endBatchEdit()
    }

    private fun span(bit: Int): CharacterStyle = when (bit) {
        1 -> StyleSpan(Typeface.BOLD)
        2 -> StyleSpan(Typeface.ITALIC)
        4 -> UnderlineSpan()
        else -> StrikethroughSpan()
    }

    private fun styled(text: CharSequence, m: Int): CharSequence {
        val out = SpannableStringBuilder(text)
        for (bit in intArrayOf(1, 2, 4, 8)) {
            if (m and bit != 0) out.setSpan(span(bit), 0, out.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        }
        return out
    }

    private fun restyle(text: CharSequence, bit: Int): CharSequence {
        val out = SpannableStringBuilder(text)
        val same = out.getSpans(0, out.length, CharacterStyle::class.java).filter {
            when (bit) {
                1 -> it is StyleSpan && it.style == Typeface.BOLD
                2 -> it is StyleSpan && it.style == Typeface.ITALIC
                4 -> it.javaClass == UnderlineSpan::class.java
                else -> it is StrikethroughSpan
            }
        }
        if (same.isEmpty()) return styled(out, bit)
        same.forEach { out.removeSpan(it) }
        return out
    }

    companion object {
        private val forkCache = HashMap<String, Boolean>()

        /**
         * Telegram-клиенты со своим именем пакета (Nekogram, exteraGram, Nagram, AyuGram и др.) не попадают
         * под проверку по имени, зато сохраняют классы экранов `org.telegram.ui.*`. Если определить пакет
         * не удалось (например, он скрыт от клавиатуры), ответ не запоминается и проверка повторится.
         */
        fun isTelegramBased(pm: PackageManager, pkg: String): Boolean {
            if (pkg.isEmpty()) return false
            forkCache[pkg]?.let { return it }
            return try {
                val info = if (Build.VERSION.SDK_INT >= 33) {
                    pm.getPackageInfo(pkg, PackageManager.PackageInfoFlags.of(PackageManager.GET_ACTIVITIES.toLong()))
                } else {
                    @Suppress("DEPRECATION")
                    pm.getPackageInfo(pkg, PackageManager.GET_ACTIVITIES)
                }
                val result = info.activities?.any { it.name.startsWith("org.telegram.ui.") } == true
                forkCache[pkg] = result
                result
            } catch (e: Exception) {
                false
            }
        }
    }
}
