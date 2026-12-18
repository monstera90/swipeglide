package com.swipeglide
// Версия: 1.11 (18.12)

import android.content.Context
import android.os.Handler
import android.os.Looper
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit

/**
 * Ленивая загрузка модели и выгрузка после простоя (время задаётся в настройках). Вся работа с моделью идёт в одном
 * фоновом потоке; [fix], [unload] и [busy] используются только из главного.
 *
 * Режим «авто» ([Prefs.AI_BACKEND_AUTO]): первый запрос считается на CPU, потому что он грузится быстро, а GPU тем
 * временем грузится в фоне отдельным движком. Когда GPU готов, он заменяет CPU-движок (тот закрывается, память не
 * держится вдвойне), и следующие запросы считаются на GPU. Подмена идёт в рабочем потоке между запросами, а не посреди
 * расчёта. Если GPU не завёлся, остаёмся на CPU и больше его не пробуем, пока пользователь не сменит режим.
 */
object AiFixer {
    private val worker = Executors.newSingleThreadScheduledExecutor()
    private val main = Handler(Looper.getMainLooper())

    // Отдельный поток для фоновой загрузки GPU: рабочий занят запросом на CPU.
    private val loader = Executors.newSingleThreadExecutor()

    // Только в потоке worker (loaded читается и из главного).
    private var backend: TextFixBackend? = null
    private var loadedPath: String? = null
    private var idle: ScheduledFuture<*>? = null
    private var gpuLoading = false

    // Растёт при каждой выгрузке: фоновая загрузка GPU, начатая до неё, видит чужое число и выбрасывает свой результат.
    @Volatile
    private var generation = 0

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
                val model = backend ?: LiteRtBackend(context, path).also {
                    backend = it
                    loadedPath = path
                    loaded = true
                }
                // Авто: пока модель считает на CPU, GPU грузим в фоне; уже на GPU — ничего не делаем.
                if (Prefs.aiBackend(context) == Prefs.AI_BACKEND_AUTO && (model as? LiteRtBackend)?.accelerated != true) {
                    loadGpuInBackground(context, path)
                }
                try {
                    job(model).also { if (model is LiteRtBackend && model.accelerated) Prefs.setAiAccelStatus(context, "ok") }
                } catch (e: Throwable) {
                    // GPU или NPU мог собрать движок, но упасть на первом же расчёте: тогда пробуем ещё раз на CPU.
                    if (model !is LiteRtBackend || !model.accelerated) throw e
                    // Наши собственные отказы («модель ответила не по делу») — не вина ускорителя.
                    if (e is IllegalStateException && e.message?.any { it in 'а'..'я' } == true) throw e
                    val label = if (model.accelerator == 2) "NPU" else "GPU"
                    Prefs.setAiAccelStatus(context, "$label не посчитал: " +
                        (e.message ?: e.javaClass.simpleName).lineSequence().firstOrNull { it.isNotBlank() }.orEmpty().take(300))
                    close()
                    val cpu = LiteRtBackend(context, path, allowAccel = false).also {
                        backend = it
                        loadedPath = path
                        loaded = true
                    }
                    job(cpu)
                }
            }
            idle = worker.schedule({ close() }, Prefs.aiIdleActive(context).toLong(), TimeUnit.MINUTES)
            main.post {
                busy = false
                done(result)
            }
        }
    }

    /**
     * Поднять GPU-движок в фоне и поставить его вместо CPU-движка. Вызывается из рабочего потока. Не пробуем, если GPU
     * уже не завёлся или не посчитал (статус хранит причину до смены режима в настройках).
     */
    private fun loadGpuInBackground(context: Context, path: String) {
        if (gpuLoading) return
        val status = Prefs.aiAccelStatus(context)
        if (status.isNotEmpty() && status != "ok") return
        gpuLoading = true
        val started = generation
        loader.execute {
            // fallback = false: если GPU не завёлся, второй CPU-движок рядом с первым не нужен.
            val gpu = if (started != generation) null else runCatching {
                LiteRtBackend(context, path, mode = 1, fallback = false)
            }.getOrNull()
            worker.execute {
                gpuLoading = false
                if (gpu == null) return@execute
                // Пока грузилось, модель выгрузили, сменили или переключили режим: готовый движок не нужен.
                if (started != generation || loadedPath != path || Prefs.aiBackend(context) != Prefs.AI_BACKEND_AUTO || !gpu.accelerated) {
                    runCatching { gpu.close() }
                    return@execute
                }
                runCatching { backend?.close() }
                backend = gpu
            }
        }
    }

    /** Выгрузить модель сейчас (сменили файл или настройки, закрывается клавиатура). */
    fun unload() {
        worker.execute {
            idle?.cancel(false)
            close()
        }
    }

    private fun close() {
        generation++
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
