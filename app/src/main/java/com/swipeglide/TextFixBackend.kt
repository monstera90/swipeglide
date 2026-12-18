package com.swipeglide
// Версия: 2.6 (18.12)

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

/** Локальная модель .litertlm на LiteRT-LM. Конструктор загружает её в память. */
class LiteRtBackend(private val context: Context, modelPath: String, allowGpu: Boolean = true) : TextFixBackend {

    /** Модель действительно считается на GPU (а не откатилась на CPU). */
    var usingGpu = false
        private set

    private val engine: Engine = run {
        val cache = context.cacheDir.path
        if (allowGpu && Prefs.aiGpu(context)) {
            // GPU есть не на всяком устройстве: не завёлся — считаем на CPU, но причину запоминаем и показываем
            // на экране «Нейросеть», иначе отказ GPU неотличим от того, что он просто не включался.
            runCatching { start(modelPath, Backend.GPU(), cache) }
                .onSuccess { usingGpu = true }
                .onFailure { Prefs.setAiGpuStatus(context, "GPU не запустился: ${reason(it)}") }
                .getOrElse { start(modelPath, Backend.CPU(), cache) }
        } else {
            start(modelPath, Backend.CPU(), cache)
        }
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

    /**
     * Время типового запроса в мс без учёта загрузки модели. Первый прогон прогревает движок (на GPU это компиляция
     * шейдеров), замеряется второй: так сравнивается то, что человек увидит при обычной работе.
     */
    fun benchmark(): Long {
        val sampler = SamplerConfig(topK = 1, topP = 0.95, temperature = 0.1)
        val instruction = Prompts.get(context, "fix")
        val request = "Исправь текст:\n$BENCH_TEXT"
        ask(instruction, request, sampler)
        val start = SystemClock.elapsedRealtime()
        ask(instruction, request, sampler)
        return SystemClock.elapsedRealtime() - start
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
            else prefill(turns, instruction("continue_raw"), text, sampler).substringBefore('\n')
            val answer = Continuation.dropReply(text, raw)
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
                prefill(turns, Prompts.get(context, "task_raw"), text, sampler).substringBefore("\n\n")
            }
            val answer = Continuation.dropReply(text, raw)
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
    private fun prefill(turns: Turns, instruction: String, text: String, sampler: SamplerConfig): String {
        val draft = text.replace(turns.start, "").replace(turns.end, "")
        val prompt = "${turns.start}user\n$instruction${turns.end}\n${turns.start}model\n$draft"
        // Session не накладывает чат-шаблон: модель получает строку как есть.
        val answer = engine.createSession(SessionConfig(samplerConfig = sampler)).use {
            it.generateContent(listOf(InputData.Text(prompt)))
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
        return engine.createConversation(config).use { it.sendMessage(request).toString() }
    }

    override fun close() = engine.close()

    private companion object {
        // Запрос и ответ вместе. Без ограничения движок резервирует контекст на всю длину, заложенную в модели,
        // а на GPU это заметно замедляет каждый запрос. Текст до AI_MAX_CHARS знаков + промпт + ответ укладываются.
        const val MAX_TOKENS = 3072

        const val BENCH_TEXT = "Вчера мы с друзьями ходили в кино, фильм был очень интересный но концовка мне не " +
            "понравилась. Потом мы зашли в кафе и долго обсуждали сюжет, а домой вернулись уже поздно ночью."
    }
}
