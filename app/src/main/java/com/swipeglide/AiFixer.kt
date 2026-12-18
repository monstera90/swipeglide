package com.swipeglide
// Версия: 1.9 (18.12)

import android.content.Context
import android.os.Handler
import android.os.Looper
import java.io.File
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit

/**
 * Ленивая загрузка модели и выгрузка после простоя (время задаётся в настройках). Вся работа с моделью идёт в одном
 * фоновом потоке; [fix], [unload] и [busy] используются только из главного.
 */
object AiFixer {
    private val worker = Executors.newSingleThreadScheduledExecutor()
    private val main = Handler(Looper.getMainLooper())

    // Только в потоке worker (loaded читается и из главного).
    private var backend: TextFixBackend? = null
    private var loadedPath: String? = null
    private var idle: ScheduledFuture<*>? = null

    @Volatile
    var loaded = false
        private set

    var busy = false
        private set

    fun fix(context: Context, text: String, done: (Result<String>) -> Unit) =
        run(context, { clean(it.fix(text), text) }, done)

    /** Продолжение для [text]: только добавляемая часть, с нужным пробелом в начале. */
    fun continueText(context: Context, text: String, done: (Result<String>) -> Unit) =
        run(context, { Continuation.join(text, it.continueText(text.trim()), Prefs.aiLength(context)) }, done)

    /** [text], переписанный в стиле [style]. */
    fun rewrite(context: Context, text: String, style: Int, done: (Result<String>) -> Unit) =
        run(context, { clean(it.rewrite(text, style), text, text.length * 2 + 100) }, done)

    /** Дополнение к задаче [text]: только добавляемая часть, с разделителем в начале. */
    fun extendTask(context: Context, text: String, done: (Result<String>) -> Unit) =
        run(context, {
            val reply = it.extendTask(text.trim())
            if (reply.continued) Continuation.joinTask(text, reply.text) else Continuation.addition(text, reply.text)
        }, done)

    /** [text] со смайликами по смыслу и стилю [style]; сами слова не меняются. */
    fun addEmoji(context: Context, text: String, style: Int, done: (Result<String>) -> Unit) =
        run(context, { model ->
            val places = Emoji.places(text)
            if (places.isEmpty()) text
            else Emoji.insert(text, places, model.emoji(Emoji.numbered(places), style), style)
        }, done)

    private fun run(context: Context, job: (TextFixBackend) -> String, done: (Result<String>) -> Unit) {
        busy = true
        worker.execute {
            idle?.cancel(false)
            // Throwable: сюда же попадают нехватка памяти и отсутствие библиотеки для процессора.
            val result = runCatching {
                val path = ModelStore.file(context).path
                // Выбрали другую модель: прежнюю выгружаем, грузим новую.
                if (backend != null && loadedPath != path) close()
                val model = backend ?: open(context, path).also {
                    backend = it
                    loadedPath = path
                    loaded = true
                }
                try {
                    job(model).also { if (model is LiteRtBackend && model.usingGpu) Prefs.setAiGpuStatus(context, "ok") }
                } catch (e: Throwable) {
                    // GPU мог собрать движок, но упасть на первом же расчёте: тогда пробуем ещё раз на CPU.
                    if (model !is LiteRtBackend || !model.usingGpu) throw e
                    // Наши собственные отказы («модель ответила не по делу») — не вина GPU.
                    if (e is IllegalStateException && e.message?.any { it in 'а'..'я' } == true) throw e
                    Prefs.setAiGpuStatus(context, "GPU не посчитал: " +
                        (e.message ?: e.javaClass.simpleName).lineSequence().firstOrNull { it.isNotBlank() }.orEmpty().take(300))
                    close()
                    val cpu = LiteRtBackend(context, path, allowGpu = false).also {
                        backend = it
                        loadedPath = path
                        loaded = true
                    }
                    job(cpu)
                }
            }
            // Загрузка на GPU дорогая (веса уходят на видеокарту, шейдеры компилируются): выгружать её через минуту
            // значит платить за неё почти каждым запросом, поэтому на GPU держим не меньше пяти минут.
            val keep = Prefs.aiIdleMinutes(context).coerceAtLeast(if ((backend as? LiteRtBackend)?.usingGpu == true) 5 else 1)
            idle = worker.schedule({ close() }, keep.toLong(), TimeUnit.MINUTES)
            main.post {
                busy = false
                done(result)
            }
        }
    }

    /**
     * Открывает модель. Если включён GPU и на этом телефоне он ещё не проверялся, один раз сравнивает скорость
     * GPU и CPU и дальше пользуется более быстрым: GPU не может оказаться медленнее CPU (на ряде Mali это бывает).
     */
    private fun open(context: Context, path: String): LiteRtBackend {
        if (!Prefs.aiGpu(context)) return LiteRtBackend(context, path, allowGpu = false)
        val key = File(path).let { it.name + ":" + it.length() }
        when (Prefs.aiGpuFaster(context, key)) {
            true -> return LiteRtBackend(context, path)
            false -> return LiteRtBackend(context, path, allowGpu = false)
            null -> Unit
        }
        val gpu = LiteRtBackend(context, path)
        if (!gpu.usingGpu) return gpu // GPU не завёлся: причина уже записана, считаем на CPU
        val gpuMs = runCatching { gpu.benchmark() }.getOrNull()
        runCatching { gpu.close() }
        if (gpuMs == null) {
            Prefs.setAiGpuStatus(context, "GPU не прошёл проверку скорости")
            Prefs.setAiGpuFaster(context, key, false)
            return LiteRtBackend(context, path, allowGpu = false)
        }
        val cpu = LiteRtBackend(context, path, allowGpu = false)
        val cpuMs = runCatching { cpu.benchmark() }.getOrNull() ?: Long.MAX_VALUE
        // GPU берём только при заметном выигрыше: при равных он греет телефон и занимает память зря.
        val faster = gpuMs < cpuMs * 0.85
        Prefs.setAiGpuFaster(context, key, faster)
        if (faster) {
            runCatching { cpu.close() }
            return LiteRtBackend(context, path)
        }
        Prefs.setAiGpuStatus(context, "GPU на этом телефоне не быстрее CPU (GPU %.1f с, CPU %.1f с)".format(gpuMs / 1000.0, cpuMs / 1000.0))
        return cpu
    }

    /** Выгрузить модель сейчас (сменили файл или настройки, закрывается клавиатура). */
    fun unload() {
        worker.execute {
            idle?.cancel(false)
            close()
        }
    }

    private fun close() {
        runCatching { backend?.close() }
        backend = null
        loadedPath = null
        loaded = false
    }

    // Убираем кавычки вокруг ответа и отбрасываем пустой или явно «разговорчивый» ответ.
    private fun clean(answer: String, source: String, limit: Int = source.length * 3 / 2 + 40): String {
        var out = answer.trim()
        for ((open, shut) in listOf('"' to '"', '«' to '»', '“' to '”')) {
            if (out.length > 1 && out.first() == open && out.last() == shut && source.first() != open) {
                out = out.substring(1, out.length - 1).trim()
            }
        }
        check(out.isNotEmpty()) { "модель вернула пустой ответ" }
        check(out.length <= limit) { "модель ответила не по делу, текст не изменён" }
        return out
    }
}
