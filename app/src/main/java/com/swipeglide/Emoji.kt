package com.swipeglide
// Версия: 1.0 (17.12)

/** Расстановка смайликов: модель только выбирает мордашку для предложения, вставляет её этот код. */
object Emoji {
    /** Предложение [text] и позиция в исходном тексте, куда встаёт смайлик; [taken] — он там уже есть. */
    class Place(val text: String, val end: Int, var taken: Boolean)

    private val OFFICIAL = listOf("🙂", "😊", "😔")
    private val LITERARY = listOf("🙂", "😊", "😌", "😉", "🤔", "😔", "😢", "😮", "🥰", "😄", "😟", "😇")
    private val ALL = LITERARY + listOf(
        "😁", "😂", "🤣", "😅", "😍", "😘", "😎", "😋", "🤗", "🤩", "🥳", "🤭", "🙃", "😏", "🙄", "😬",
        "😕", "😞", "😭", "🥺", "😲", "😱", "😳", "😠", "😡", "😴", "🤒",
    )

    // Конец предложения: знак, за которым не идёт строчная буква (чтобы не резать «т. е.»), или конец строки.
    private val END = Regex("[.!?…]+[\"»”)]*(?![^\\S\\n]*\\p{Ll})(?=\\s|$)|(?=\\n)|$")

    fun allowed(style: Int): List<String> = when (style) {
        2 -> OFFICIAL
        3 -> LITERARY
        else -> ALL
    }

    // Сколько смайликов максимум на [count] предложений.
    private fun limit(style: Int, count: Int): Int = when (style) {
        1 -> count
        2 -> 1 + count / 6
        3 -> (count + 2) / 3
        else -> (count + 1) / 2
    }

    private fun isEmoji(code: Int) = code >= 0x1F000 || code in 0x2600..0x27BF

    fun places(text: String): List<Place> {
        val out = mutableListOf<Place>()
        var start = 0
        for (match in END.findAll(text)) {
            val end = match.range.last + 1
            if (end <= start) continue
            val part = text.substring(start, end)
            start = end
            val body = part.trim()
            if (body.isEmpty()) continue
            // Смайлик сразу после знака относится к предыдущему предложению.
            if (isEmoji(body.codePointAt(0))) out.lastOrNull()?.taken = true
            if (body.none { it.isLetterOrDigit() }) continue
            val taken = isEmoji(body.codePointBefore(body.length))
            out.add(Place(body, end - (part.length - part.trimEnd().length), taken))
        }
        return out
    }

    fun numbered(places: List<Place>): String =
        places.mapIndexed { i, place -> "${i + 1}. ${place.text}" }.joinToString("\n")

    private val LINE = Regex("^\\s*(\\d+)\\s*[.:)\\-–—]?(.*)$")

    /** [text] со смайликами из ответа модели; лишние, незнакомые и повторные отбрасываются. */
    fun insert(text: String, places: List<Place>, answer: String, style: Int): String {
        val allowed = allowed(style)
        fun face(line: String): String? =
            allowed.map { it to line.indexOf(it) }.filter { it.second >= 0 }.minByOrNull { it.second }?.first

        val chosen = sortedMapOf<Int, String>()
        for (line in answer.lines()) {
            val match = LINE.find(line) ?: continue
            val index = (match.groupValues[1].toIntOrNull() ?: continue) - 1
            if (index in places.indices) face(match.groupValues[2])?.let { chosen[index] = it }
        }
        // Одно предложение: модель могла ответить без номера.
        if (chosen.isEmpty() && places.size == 1) face(answer)?.let { chosen[0] = it }

        val picked = chosen.entries.filter { !places[it.key].taken }.take(limit(style, places.size))
        val out = StringBuilder(text)
        // С конца, чтобы вставки не сдвигали ещё не обработанные позиции.
        for (entry in picked.asReversed()) out.insert(places[entry.key].end, " ${entry.value}")
        return out.toString()
    }
}
