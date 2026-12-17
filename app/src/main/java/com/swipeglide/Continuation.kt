package com.swipeglide
// Версия: 1.3 (17.12)

/** Приведение ответа модели к тому, что можно дописать к тексту пользователя. */
object Continuation {
    private val END = Regex("[.!?…]+[\"»)]*(?=\\s|$)")

    private val REPLY = Regex(
        "^(у меня|(у нас )?вс[её] (хорошо|отлично|нормально|в порядке|по-старому|ок)|дела (хорошо|отлично|нормально|идут)|" +
            "я (в порядке|хорошо|нормально|отлично)|тоже (хорошо|нормально|неплохо)|пока (вс[её] )?(хорошо|нормально)|" +
            "да вс[её]|спасибо|нормально|отлично|хорошо|неплохо|потихоньку|помаленьку|(да|нет)[,.!]|конечно|" +
            "i'm |i am |fine|good[,.!]|thanks|not bad)",
        RegexOption.IGNORE_CASE,
    )
    private val SENTENCES = Regex("(?<=[.!?…])\\s+")

    /** Где в [text] кончается последний недавний вопрос автора (позиция после «?»); 0 — вопроса нет. */
    fun questionEnd(text: String): Int {
        val last = text.lastIndexOf('?')
        return if (last < 0 || text.length - last > 300) 0 else last + 1
    }

    /**
     * Если автор задал вопрос, отрезает от [answer] всё начиная с первого предложения, похожего на ответ
     * собеседника. Пустая строка — весь ответ был таким.
     */
    fun dropReply(text: String, answer: String): String {
        val out = answer.trim().trim('"', '«', '»').trim()
        if (questionEnd(text) == 0) return out
        return out.split(SENTENCES)
            .takeWhile { !REPLY.containsMatchIn(it.trimStart('—', '–', '-', ' ', '"', '«')) }
            .joinToString(" ")
    }

    fun join(text: String, answer: String, length: Int): String {
        var out = answer.trim().removeSurrounding("\"").removeSurrounding("«", "»").trim()
        val head = text.trim()
        val finished = END.findAll(head).lastOrNull()?.range?.last == head.lastIndex
        out = dropRepeat(head, out)
        // Не больше, чем просили: конец начатой фразы и ещё одно предложение.
        val max = when (length) {
            0 -> 1
            2 -> if (finished) 3 else 4
            else -> if (finished) 1 else 2
        }
        val ends = END.findAll(out).take(max).toList()
        if (ends.size == max) out = out.substring(0, ends.last().range.last + 1)
        check(out.isNotEmpty()) { "модель не предложила продолжения" }
        check(out.length <= if (length == 2) 800 else 400) { "модель ответила слишком длинно, текст не изменён" }
        if (finished) out = out.replaceFirstChar { it.uppercase() }
        val space = !text.last().isWhitespace() && (out.first().isLetterOrDigit() || out.first() in "—–(«")
        return if (space) " $out" else out
    }

    // Модели любят повторить начало: убираем самый длинный повтор конца текста (целыми словами).
    private fun dropRepeat(head: String, answer: String): String {
        for (start in head.indices) {
            if (start > 0 && !head[start - 1].isWhitespace()) continue
            val tail = head.substring(start)
            if (tail.length < 4 || !answer.startsWith(tail, ignoreCase = true)) continue
            val rest = answer.substring(tail.length)
            if (rest.isEmpty() || !rest.first().isLetterOrDigit()) return rest.trim()
        }
        return answer
    }
}
