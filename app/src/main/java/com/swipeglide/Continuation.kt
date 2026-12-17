package com.swipeglide
// Версия: 1.2 (17.12)

/** Приведение ответа модели к тому, что можно дописать к тексту пользователя. */
object Continuation {
    private val END = Regex("[.!?…]+[\"»)]*(?=\\s|$)")

    private val REPLY = Regex(
        "^(у меня|вс[её] (хорошо|отлично|нормально|в порядке)|спасибо|нормально|отлично|неплохо|" +
            "(хорошо|да|нет)[,.!]|конечно|i'm |i am |fine|good[,.!]|thanks|not bad)",
        RegexOption.IGNORE_CASE,
    )

    /** Текст кончается вопросом, а [answer] похож на ответ собеседника, а не на продолжение автора. */
    fun isReply(text: String, answer: String): Boolean =
        text.trim().endsWith("?") && REPLY.containsMatchIn(answer.trim().trimStart('"', '«', '—', '-', ' '))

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
