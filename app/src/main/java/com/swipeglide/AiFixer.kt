package com.swipeglide
// Версия: 1.13 (19.12)

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit

/**
 * Ленивая загрузка модели и выгрузка после простоя (время задаётся в настройках). Вся работа с моделью идёт в одном
 * фоновом потоке; [fix], [unload] и [busy] используются только из главного.
 *
 * Авто-режим ([Prefs.AI_AUTO]): первый запрос считается на CPU, потому что GPU грузится долго; пока CPU считает, GPU
 * грузится в фоне (отдельный поток [loader]). Когда он готов, следующие запросы идут на нём, а CPU-движок выгружается.
 * Не завёлся GPU — остаёмся на CPU до выгрузки.
 */
object AiFixer {
    private val worker = Executors.newSingleThreadScheduledExecutor()
    private val loader = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())

    // Фоновая загрузка GPU в авто-режиме: общее для worker и loader, под lock.
    private val lock = Any()
    private var warm: LiteRtBackend? = null
    private var warmPath: String? = null
    private var generation = 0

    // Только в потоке worker (loaded читается и из главного).
    private var backend: TextFixBackend? = null
    private var loadedPath: String? = null
    private var idle: ScheduledFuture<*>? = null

    @Volatile
    var loaded = false
        private set

    // Что делает нейросеть прямо сейчас, для экрана «Нейросеть»: этап и время его начала. [bg*] — загрузка GPU в фоне.
    @Volatile private var stageText = ""
    @Volatile private var stageSince = 0L
    @Volatile private var bgText = ""
    @Volatile private var bgSince = 0L
    @Volatile private var lastNote = ""
    @Volatile private var bgNote = ""
    @Volatile private var detail = ""

    fun stage(text: String) {
        stageText = text
        stageSince = SystemClock.elapsedRealtime()
    }

    fun bgStage(text: String) {
        bgText = text
        bgSince = SystemClock.elapsedRealtime()
    }

    private fun clock(ms: Long): String = "%d:%02d".format(ms / 60000, ms / 1000 % 60)

    private fun modeName(code: Int) = when (code) { 1 -> "GPU"; 2 -> "NPU"; else -> "CPU" }

    /** Текст для экрана: текущие этапы с таймером и итог последнего запроса; пусто — ничего не происходит. */
    fun progress(): String {
        val now = SystemClock.elapsedRealtime()
        val lines = ArrayList<String>()
        if (stageText.isNotEmpty()) lines += "⏳ $stageText — ${clock(now - stageSince)}"
        if (bgText.isNotEmpty()) lines += "⏳ В фоне: $bgText — ${clock(now - bgSince)}"
        if (lastNote.isNotEmpty()) lines += lastNote
        if (detail.isNotEmpty()) lines += detail
        if (bgNote.isNotEmpty()) lines += bgNote
        return lines.joinToString("\n")
    }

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
            var loadMs = 0L
            var jobMs = 0L
            var where = "CPU"
            detail = ""
            val started = SystemClock.elapsedRealtime()
            // Throwable: сюда же попадают нехватка памяти и отсутствие библиотеки для процессора.
            val result = runCatching {
                val mode = Prefs.aiBackend(context)
                val auto = mode == Prefs.AI_AUTO
                val path = ModelStore.file(context).path
                // Выбрали другую модель: прежнюю выгружаем, грузим новую.
                if (backend != null && loadedPath != path) close()
                if (auto) adoptWarm(path)
                val fresh = backend == null
                if (fresh) stage("Загрузка модели на ${modeName(if (auto) Prefs.AI_CPU else mode)}")
                val model = backend ?: LiteRtBackend(context, path, if (auto) Prefs.AI_CPU else mode).also {
                    backend = it
                    loadedPath = path
                    loaded = true
                }
                if (model is LiteRtBackend) where = modeName(model.accelerator)
                if (fresh) loadMs = SystemClock.elapsedRealtime() - started
                stage("Нейросеть обрабатывает запрос")
                val jobStart = SystemClock.elapsedRealtime()
                // CPU уже готов и сейчас начнёт считать: самое время грузить GPU в фоне.
                if (auto && model is LiteRtBackend && !model.accelerated) startWarming(context, path)
                // Падение драйвера NPU посреди расчёта не перехватить: метка остаётся, и NPU больше не пробуется.
                (model as? LiteRtBackend)?.stats?.reset()
                val guardNpu = model is LiteRtBackend && model.accelerator == 2
                if (guardNpu) Prefs.setNpuGuard(context, true)
                try {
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
                        // В авто-режиме GPU больше не пробуем до выгрузки: отметка о попытке сохраняется.
                        if (auto) synchronized(lock) { warmPath = path }
                        where = "CPU (откат)"
                        val cpu = LiteRtBackend(context, path, Prefs.AI_CPU).also {
                            backend = it
                            loadedPath = path
                            loaded = true
                        }
                        job(cpu)
                    }
                } finally {
                    jobMs = SystemClock.elapsedRealtime() - jobStart
                    detail = (backend as? LiteRtBackend)?.stats?.describe().orEmpty()
                    if (guardNpu) Prefs.setNpuGuard(context, false)
                }
            }
            stage("")
            lastNote = result.fold(
                { "Последний запрос: считал $where; загрузка модели ${if (loadMs > 0) clock(loadMs) else "не понадобилась"}, расчёт ${clock(jobMs)}." },
                { "Последний запрос не удался: ${(it.message ?: it.javaClass.simpleName).lineSequence().firstOrNull { l -> l.isNotBlank() }.orEmpty().take(200)}" },
            )
            idle = worker.schedule({ close() }, Prefs.aiIdleActive(context).toLong(), TimeUnit.MINUTES)
            main.post {
                busy = false
                done(result)
            }
        }
    }

    /** Авто-режим: если GPU в фоне загрузился, переходим на него, а CPU-движок выгружаем. Только из worker. */
    private fun adoptWarm(path: String) {
        val ready = synchronized(lock) {
            val w = warm
            if (w != null && warmPath == path) w.also { warm = null } else null
        } ?: return
        if (backend !== ready) runCatching { backend?.close() }
        backend = ready
        loadedPath = path
        loaded = true
    }

    /** Авто-режим: начать загрузку GPU в фоне (один раз на модель до выгрузки). */
    private fun startWarming(context: Context, path: String) {
        val gen = synchronized(lock) {
            if (warmPath == path) return
            warmPath = path
            generation
        }
        loader.execute {
            // Без отката на CPU: CPU-движок у авто-режима уже есть. Причина отказа GPU пишется в статус внутри.
            bgNote = ""
            bgStage("Загрузка GPU")
            val began = SystemClock.elapsedRealtime()
            val gpu = runCatching { LiteRtBackend(context, path, 1, cpuFallback = false) }.getOrNull()
            bgStage("")
            bgNote = if (gpu != null) "GPU загрузился в фоне за ${clock(SystemClock.elapsedRealtime() - began)}: следующие запросы пойдут на нём."
            else "GPU в фоне не загрузился, считаю на CPU."
            synchronized(lock) {
                if (gpu != null && gen == generation && warmPath == path) warm = gpu
                else if (gpu != null) runCatching { gpu.close() }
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
        runCatching { backend?.close() }
        backend = null
        loadedPath = null
        loaded = false
        // Загрузка GPU, что ещё идёт в фоне, закончится впустую: её результат отбросит новое поколение.
        synchronized(lock) {
            generation++
            warm?.let { runCatching { it.close() } }
            warm = null
            warmPath = null
        }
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
