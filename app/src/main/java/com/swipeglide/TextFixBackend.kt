package com.swipeglide
// Версия: 3.3 (19.12)

import android.content.Context
import android.os.SystemClock
import com.google.ai.edge.litertlm.Backend
import com.google.ai.edge.litertlm.Contents
import com.google.ai.edge.litertlm.ConversationConfig
import com.google.ai.edge.litertlm.Engine
import com.google.ai.edge.litertlm.EngineConfig
import com.google.ai.edge.litertlm.InputData
import com.google.ai.edge.litertlm.SamplerConfig
import com.google.ai.edge.litertlm.SessionConfig

/** Кто исправляет текст. Сейчас это локальная модель; работа через API станет второй реализацией. */
interface TextFixBackend : AutoCloseable {
    /** Долгий блокирующий вызов: только не из главного потока. */
    fun fix(text: String): String

    /** Продолжение текста; тоже блокирующий вызов. */
    fun continueText(text: String): String

    /** Переписать текст в стиле [style] (Prefs.aiStyle: 1…3); блокирующий вызов. */
    fun rewrite(text: String, style: Int): String

    /** Дополнение к задаче [text]; блокирующий вызов. */
    fun extendTask(text: String): TaskReply

    /** Смайлики для пронумерованных предложений: ответ строками «номер: смайлик»; блокирующий вызов. */
    fun emoji(numbered: String, style: Int): String
}

/** Ответ на «✍»; [continued] — модель дописывала сам текст автора, а не отвечала отдельной репликой. */
class TaskReply(val text: String, val continued: Boolean)

/**
 * Локальная модель .litertlm на LiteRT-LM. Конструктор загружает её в память. [mode]: 0 — CPU, 1 — GPU, 2 — NPU
 * (по умолчанию выбранный в настройках). [cpuFallback] ложно — не откатываться на CPU, а бросить ошибку (так грузится GPU
 * в фоне: CPU-движок у авто-режима уже есть).
 */
class LiteRtBackend(
    private val context: Context,
    modelPath: String,
    mode: Int = Prefs.aiBackend(context),
    private val cpuFallback: Boolean = true,
) : TextFixBackend {

    /** Диагностика запроса: вызовы модели, знаки в промпте и ответе, время самой модели (без разбора ответа). */
    class Stats {
        var calls = 0
        var promptChars = 0
        var answerChars = 0
        var ms = 0L

        fun reset() {
            calls = 0
            promptChars = 0
            answerChars = 0
            ms = 0L
        }

        fun describe(): String {
            if (calls == 0) return ""
            val sec = ms / 1000.0
            val rate = if (ms > 0) answerChars * 1000.0 / ms else 0.0
            return "Вызовов модели: $calls; промпт $promptChars зн., ответ $answerChars зн.; " +
                "модель считала %.1f с (%.1f зн./с).".format(sec, rate)
        }
    }

    val stats = Stats()

    private fun measured(promptChars: Int, block: () -> String): String {
        val began = SystemClock.elapsedRealtime()
        var answer = ""
        try {
            answer = block()
            return answer
        } finally {
            stats.calls++
            stats.promptChars += promptChars
            stats.answerChars += answer.length
            stats.ms += SystemClock.elapsedRealtime() - began
        }
    }

    /** На чём модель действительно считается: 0 — CPU (в том числе после отката), 1 — GPU, 2 — NPU. */
    var accelerator = 0
        private set

    /** Модель считается на GPU или NPU, а не откатилась на CPU. */
    val accelerated: Boolean get() = accelerator != 0

    private val engine: Engine = run {
        val cache = context.cacheDir.path
        when (mode) {
            1 -> startAccelerated(1, "GPU", modelPath, cache) { Backend.GPU() }
            2 -> startAccelerated(2, "NPU", modelPath, cache) {
                // Библиотеки NPU приложение везёт с собой (litert-npu-runtime-mediatek), движок ищет их в этой папке.
                Backend.NPU(nativeLibraryDir = context.applicationInfo.nativeLibraryDir)
            }
            else -> start(modelPath, Backend.CPU(), cache)
        }
    }

    /**
     * GPU и NPU есть не на всяком устройстве: не завёлся — считаем на CPU, но причину запоминаем и показываем
     * на экране «Нейросеть», иначе отказ неотличим от того, что он просто не включался.
     * Драйвер NPU может оборвать весь процесс (SIGSEGV), а это не перехватить. Поэтому NPU сначала пробуется в отдельном
     * процессе ([NpuProbe]): упал он — упала проверка, а не клавиатура. Плюс сторож в настройках на случай падения позже.
     */
    private fun startAccelerated(code: Int, label: String, path: String, cache: String, make: () -> Backend): Engine {
        var failure: String? = null
        // Этап для экрана «Нейросеть»: загрузка GPU в фоне пишется отдельной строкой.
        fun say(text: String) = if (cpuFallback) AiFixer.stage(text) else AiFixer.bgStage(text)
        if (code == 2) {
            failure = if (Prefs.npuGuard(context)) {
                "в прошлый раз NPU оборвал процесс (сбой драйвера), повторно не пробую; " +
                    "выберите NPU заново, чтобы попробовать ещё раз"
            } else {
                probeNpu(path, cache)
            }
        }
        if (failure == null) {
            if (code == 2) Prefs.setNpuGuard(context, true)
            say("Загрузка модели на $label")
            try {
                val engine = start(path, make(), cache)
                accelerator = code
                return engine
            } catch (e: Throwable) {
                failure = reason(e)
            } finally {
                if (code == 2) Prefs.setNpuGuard(context, false)
            }
        }
        Prefs.setAiAccelStatus(context, "$label не запустился: $failure")
        if (!cpuFallback) error("$label не запустился: $failure")
        return try {
            start(path, Backend.CPU(), cache)
        } catch (e: Throwable) {
            // Модель, скомпилированная под NPU, на CPU не идёт: тогда причина отказа NPU — главная.
            if (code == 2) error("NPU не запустился ($failure); на CPU эта модель не работает: ${reason(e)}")
            throw e
        }
    }

    /** `null` — NPU в отдельном процессе завёлся (или уже проверялся для этой модели), иначе причина. */
    private fun probeNpu(path: String, cache: String): String? {
        val signature = NpuProbe.signature(context, path)
        if (Prefs.npuProbeOk(context) == signature) return null
        val say = if (cpuFallback) AiFixer::stage else AiFixer::bgStage
        say("Проверка NPU в отдельном процессе: идёт компиляция модели под NPU, это может занять несколько минут (до 10)")
        val problem = NpuProbe.run(context, path, cache)
        if (problem == null) {
            Prefs.setNpuProbeOk(context, signature)
            return null
        }
        return "проверка в отдельном процессе не пройдена: $problem"
    }

    private fun reason(e: Throwable): String =
        (e.message ?: e.javaClass.simpleName).lineSequence().firstOrNull { it.isNotBlank() }.orEmpty().take(300)

    private fun start(path: String, backend: Backend, cache: String): Engine {
        val engine = Engine(EngineConfig(modelPath = path, backend = backend, maxNumTokens = MAX_TOKENS, cacheDir = cache))
        try {
            engine.initialize()
        } catch (e: Throwable) {
            runCatching { engine.close() }
            throw e
        }
        return engine
    }

    override fun fix(text: String): String {
        return ask(Prompts.get(context, "fix"), "Исправь текст:\n$text", SamplerConfig(topK = 1, topP = 0.95, temperature = 0.1))
    }

    override fun continueText(text: String): String {
        val base = when (Prefs.aiCreativity(context)) {
            0 -> 0.3
            2 -> 0.9
            else -> 0.6
        }
        val length = Prefs.aiLength(context)
        val turns = turns()
        // Три попытки. Ответ годится, только если из него выйдет вставка (Continuation.usable): раньше проверялась лишь
        // непустота, а ответ, повторявший конец текста, пропускался и падал уже при сборке, без повторов.
        // Температура растёт с каждой попыткой: при низкой одинаковые ответы (часто — сразу конец реплики) повторялись.
        // Последняя попытка — обычным чатом, даже для Gemma: законченный текст в начале реплики модели она нередко
        // считает готовым сообщением и сразу заканчивает ход.
        repeat(3) { attempt ->
            val sampler = SamplerConfig(topK = 20, topP = 0.9, temperature = minOf(base + 0.2 * attempt, 1.1), seed = attempt)
            val raw = if (turns == null || attempt == 2) askChat(text, sampler)
            else prefill(turns, instruction("continue_raw") + "\n" + Continuation.NOT_REPLY, text, sampler, CONTINUE_SHOTS)
                .substringBefore('\n')
            val answer = Continuation.dropReply(text, raw, assistant = true)
            if (Continuation.usable(text, answer, length)) return answer
        }
        error("модель не предложила продолжения, попробуйте ещё раз")
    }

    override fun rewrite(text: String, style: Int): String {
        val instruction = Prompts.get(context, "rewrite") + "\n" + Prompts.get(context, "rewrite_$style")
        return ask(instruction, "Перепиши текст:\n$text", SamplerConfig(topK = 20, topP = 0.9, temperature = 0.4))
    }

    // Как у «→»: текст задачи — начало реплики самой модели, иначе она отвечает на него.
    // Незнакомая модель работает через обычный чат: ей нужна инструкция, что именно добавить.
    override fun extendTask(text: String): TaskReply {
        val turns = turns()
        repeat(3) { attempt ->
            val sampler = SamplerConfig(topK = 40, topP = 0.9, temperature = 0.5, seed = attempt)
            val raw = if (turns == null) {
                ask(Prompts.get(context, "task"), "Задача: $text\nДополнение:", sampler)
            } else {
                prefill(turns, Prompts.get(context, "task_raw") + "\n" + Continuation.NOT_REPLY, text, sampler, TASK_SHOTS)
                    .substringBefore("\n\n")
            }
            val answer = Continuation.dropReply(text, raw, assistant = true)
            if (answer.isNotEmpty()) return TaskReply(answer, turns != null)
        }
        error("модель не предложила дополнения, попробуйте ещё раз")
    }

    override fun emoji(numbered: String, style: Int): String {
        // Список разрешённых добавляется кодом: правка промпта не разойдётся с фильтром ответа.
        val instruction = Prompts.get(context, "emoji") + "\n" + Prompts.get(context, "emoji_$style") +
            "\nРазрешены только эти смайлики: ${Emoji.allowed(style).joinToString(" ")}"
        return ask(instruction, "$numbered\nОтвет:", SamplerConfig(topK = 20, topP = 0.9, temperature = 0.3))
    }

    /** Разметка реплик модели; нужна, чтобы собрать запрос вручную. */
    private class Turns(val start: String, val end: String)

    // Семейство узнаём по имени выбранного файла; незнакомая модель работает через обычный чат.
    private fun turns(): Turns? {
        val name = ModelStore.name(context).lowercase().replace("-", "").replace("_", "")
        return when {
            "gemma4" in name -> Turns("<|turn>", "<turn|>")
            "gemma3" in name -> Turns("<start_of_turn>", "<end_of_turn>")
            else -> null
        }
    }

    private fun instruction(key: String): String =
        listOf(key, "length_${Prefs.aiLength(context)}", "style_${Prefs.aiStyle(context)}")
            .joinToString("\n") { Prompts.get(context, it) }

    // Текст автора кладём в начало незакрытой реплики модели: она дописывает его, а не отвечает.
    // Одного этого мало: после «?» реплика модели читается как начало ответа. Поэтому перед ней идут образцы, то есть
    // прошлые реплики модели [shots], где она сама задаёт вопрос и сама же продолжает своё сообщение, не отвечая.
    private fun prefill(turns: Turns, instruction: String, text: String, sampler: SamplerConfig, shots: List<String> = emptyList()): String {
        var draft = text.replace(turns.start, "").replace(turns.end, "")
        // Запрос и ответ вместе должны уместиться в MAX_TOKENS: сверх этого движок отказывает, а на устройстве это может
        // оборвать процесс клавиатуры. Поэтому образцы берутся лишь пока есть место, а слишком длинный текст
        // обрезается с начала (дописывается всё равно его конец).
        val markup = 4 * (turns.start.length + turns.end.length) + 16
        var room = PROMPT_CHARS - instruction.length - markup - draft.length
        if (room < 0) {
            val tail = draft.takeLast(maxOf(draft.length + room, 200))
            draft = tail.substringAfter(' ', tail).trimStart()
            room = 0
        }
        val chosen = ArrayList<String>()
        for (shot in shots) {
            val cost = shot.length + 2 * (turns.start.length + turns.end.length) + NEXT.length + 16
            if (cost > room) break
            room -= cost
            chosen += shot
        }
        val prompt = StringBuilder()
        prompt.append(turns.start).append("user\n").append(instruction).append(turns.end).append('\n')
        for (shot in chosen) {
            prompt.append(turns.start).append("model\n").append(shot).append(turns.end).append('\n')
            prompt.append(turns.start).append("user\n").append(NEXT).append(turns.end).append('\n')
        }
        prompt.append(turns.start).append("model\n").append(draft)
        // Session не накладывает чат-шаблон: модель получает строку как есть.
        val answer = measured(prompt.length) {
            engine.createSession(SessionConfig(samplerConfig = sampler)).use {
                it.generateContent(listOf(InputData.Text(prompt.toString())))
            }
        }
        return answer.substringBefore(turns.end).trimStart()
    }

    private fun askChat(text: String, sampler: SamplerConfig): String {
        // Вопрос автора подаётся отдельно, как уже отправленный: так модель реже на него отвечает.
        val cut = Continuation.questionEnd(text)
        val request = if (cut == 0) {
            "Сообщение: «$text»\nЧто отправитель напишет дальше:"
        } else {
            val after = text.substring(cut).trim()
            "Отправитель уже спросил собеседника: «${text.substring(0, cut).takeLast(300)}»\n" +
                (if (after.isEmpty()) "" else "После вопроса он уже написал: «$after»\n") +
                "Ответ собеседника ещё не получен. Что отправитель напишет дальше:"
        }
        return ask(instruction("continue"), request, sampler)
    }

    // На каждый запрос — новый разговор: прошлые тексты модель не помнит.
    private fun ask(instruction: String, request: String, sampler: SamplerConfig): String {
        val config = ConversationConfig(systemInstruction = Contents.of(instruction), samplerConfig = sampler)
        return measured(instruction.length + request.length) {
            engine.createConversation(config).use { it.sendMessage(request).toString() }
        }
    }

    override fun close() = engine.close()

    companion object {
        // Запрос и ответ вместе. Без ограничения движок резервирует контекст на всю длину, заложенную в модели,
        // а на GPU это заметно замедляет каждый запрос. Текст до AI_MAX_CHARS знаков + промпт + ответ укладываются.
        const val MAX_TOKENS = 3072

        // Просьба между образцами: что именно просили, неважно, важна лишь разметка «реплика пользователя — реплика модели».
        private const val NEXT = "Ещё одно."

        // Сколько знаков может занять весь запрос (инструкция, образцы, текст автора): остальное из MAX_TOKENS — ответу.
        private const val PROMPT_CHARS = 4600

        // Образцы для «→»: целое сообщение автора, где после вопроса он сам продолжает мысль. Среди них вопрос, который
        // звучит как обращение к помощнику: именно на такие модель норовит ответить.
        private val CONTINUE_SHOTS = listOf(
            "Как дела? Давно тебя не слышно, расскажи, что нового.",
            "Как перенести контакты со старого телефона на новый? Старый уже не включается, но карта памяти цела.",
            "Привет! Я сегодня задержусь, начинайте без меня и не ждите.",
            "Где лучше купить зимние шины? Хочу взять недорогие, но чтобы не шумели на трассе.",
        )

        // Образцы для «✍»: постановка задачи, которую автор доводит до конца сам, в том числе начатая вопросом.
        private val TASK_SHOTS = listOf(
            "Сделай в приложении кнопку экспорта заметок в файл. В файл должны попадать заголовок, текст и дата изменения " +
                "каждой заметки. После сохранения покажи сообщение с именем файла, а если сохранить не удалось, объясни причину.",
            "Как настроить автоматическое резервное копирование фото с телефона на компьютер? Нужна понятная инструкция " +
                "без платных сервисов. Отдельно напиши, как проверить, что копии действительно появились, и что делать, если место кончится.",
            "Нужно, чтобы клавиатура запоминала последние десять скопированных сообщений. Показывай их списком над клавишами, " +
                "по нажатию вставляй текст в поле. Если сообщение уже есть в списке, не дублируй его.",
        )
    }
}
