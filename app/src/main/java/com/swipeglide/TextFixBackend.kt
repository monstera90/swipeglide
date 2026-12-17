package com.swipeglide
// Версия: 1.5 (17.12)

import android.content.Context
import com.google.ai.edge.litertlm.Backend
import com.google.ai.edge.litertlm.Contents
import com.google.ai.edge.litertlm.ConversationConfig
import com.google.ai.edge.litertlm.Engine
import com.google.ai.edge.litertlm.EngineConfig
import com.google.ai.edge.litertlm.SamplerConfig

/** Кто исправляет текст. Сейчас это локальная модель; работа через API станет второй реализацией. */
interface TextFixBackend : AutoCloseable {
    /** Долгий блокирующий вызов: только не из главного потока. */
    fun fix(text: String): String

    /** Продолжение текста; тоже блокирующий вызов. */
    fun continueText(text: String): String
}

/** Локальная модель .litertlm на LiteRT-LM. Конструктор загружает её в память. */
class LiteRtBackend(private val context: Context, modelPath: String) : TextFixBackend {

    private val engine: Engine = run {
        val cache = context.cacheDir.path
        if (Prefs.aiGpu(context)) {
            // GPU есть не на всяком устройстве: не завёлся — считаем на CPU.
            runCatching { start(modelPath, Backend.GPU(), cache) }
                .getOrElse { start(modelPath, Backend.CPU(), cache) }
        } else {
            start(modelPath, Backend.CPU(), cache)
        }
    }

    private fun start(path: String, backend: Backend, cache: String): Engine {
        val engine = Engine(EngineConfig(modelPath = path, backend = backend, cacheDir = cache))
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
        val instruction = listOf("continue", "length_${Prefs.aiLength(context)}", "style_${Prefs.aiStyle(context)}")
            .joinToString("\n") { Prompts.get(context, it) }
        val temperature = when (Prefs.aiCreativity(context)) {
            0 -> 0.3
            2 -> 0.9
            else -> 0.6
        }
        val sampler = SamplerConfig(topK = 20, topP = 0.9, temperature = temperature)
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
        // Ответы на собственный вопрос отбрасываются; даём модели три попытки.
        repeat(3) {
            val answer = Continuation.dropReply(text, ask(instruction, request, sampler))
            if (answer.isNotEmpty()) return answer
        }
        error("модель отвечает на вопрос вместо продолжения, попробуйте ещё раз")
    }

    // На каждый запрос — новый разговор: прошлые тексты модель не помнит.
    private fun ask(instruction: String, request: String, sampler: SamplerConfig): String {
        val config = ConversationConfig(systemInstruction = Contents.of(instruction), samplerConfig = sampler)
        return engine.createConversation(config).use { it.sendMessage(request).toString() }
    }

    override fun close() = engine.close()
}
