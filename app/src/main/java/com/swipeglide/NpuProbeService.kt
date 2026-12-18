package com.swipeglide
// Версия: 1.0 (18.12)

import android.app.Service
import android.content.Intent
import android.os.Binder
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.Parcel
import android.os.Process
import com.google.ai.edge.litertlm.Backend
import com.google.ai.edge.litertlm.Contents
import com.google.ai.edge.litertlm.ConversationConfig
import com.google.ai.edge.litertlm.Engine
import com.google.ai.edge.litertlm.EngineConfig
import com.google.ai.edge.litertlm.SamplerConfig

/**
 * Проверка NPU в отдельном процессе (`:npuprobe`, см. AndroidManifest.xml). Драйвер NPU на части телефонов обрывает весь
 * процесс (SIGSEGV), и это не перехватить; пусть падает этот процесс, а не клавиатура. Загружает модель на NPU, считает
 * одно короткое сообщение и закрывается вместе с процессом, освобождая память. Настроек приложения не читает:
 * всё нужное приходит в запросе. Обмен — прямой Binder без AIDL; клиент — [NpuProbe].
 */
class NpuProbeService : Service() {

    override fun onBind(intent: Intent?): IBinder = object : Binder() {
        override fun onTransact(code: Int, data: Parcel, reply: Parcel?, flags: Int): Boolean {
            when (code) {
                CODE_PID -> reply?.writeInt(Process.myPid())
                CODE_PROBE -> {
                    val path = data.readString().orEmpty()
                    val cache = data.readString().orEmpty()
                    val libDir = data.readString().orEmpty()
                    val answer = runCatching { probe(path, cache, libDir) }
                        .fold({ "ok" }, { (it.message ?: it.javaClass.simpleName).lineSequence().firstOrNull { l -> l.isNotBlank() }.orEmpty().take(300) })
                    reply?.writeString(answer)
                    // Процесс больше не нужен: вместе с ним уходят модель и драйвер.
                    Handler(Looper.getMainLooper()).postDelayed({ Process.killProcess(Process.myPid()) }, 300)
                }
                else -> return super.onTransact(code, data, reply, flags)
            }
            return true
        }
    }

    private fun probe(path: String, cache: String, libDir: String) {
        val engine = Engine(
            EngineConfig(modelPath = path, backend = Backend.NPU(nativeLibraryDir = libDir),
                maxNumTokens = LiteRtBackend.MAX_TOKENS, cacheDir = cache)
        )
        try {
            engine.initialize()
            val config = ConversationConfig(
                systemInstruction = Contents.of("Отвечай одним словом."),
                samplerConfig = SamplerConfig(topK = 1, topP = 0.95, temperature = 0.1),
            )
            engine.createConversation(config).use { it.sendMessage("Привет").toString() }
        } finally {
            runCatching { engine.close() }
        }
    }

    companion object {
        const val CODE_PROBE = Binder.FIRST_CALL_TRANSACTION
        const val CODE_PID = Binder.FIRST_CALL_TRANSACTION + 1
    }
}
