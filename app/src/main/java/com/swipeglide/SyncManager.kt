package com.swipeglide
// Версия: 1.0 (17.12)

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.util.Base64
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Синхронизация через один файл [PATH] в приватном репозитории GitHub пользователя.
 * Порядок: скачать → слить ([SyncMerge]) → записать в репозиторий с проверкой sha → применить
 * на устройстве. Пока запись не принята, на устройстве ничего не меняется; если другое устройство
 * успело записать раньше, GitHub отвечает конфликтом и всё повторяется сначала.
 *
 * Сеть — в фоновом потоке; чтение и изменение локальных данных — в главном, там же, где клавиатура
 * запоминает слова, поэтому набранное во время синхронизации не теряется.
 * Буфер обмена не синхронизируется: в нём бывают пароли.
 */
object SyncManager {

    private const val PATH = "swipeglide-sync.json"
    private const val CONFIG = "sync_config.json"
    private const val BASE = "sync_base.json"
    private const val AUTO_INTERVAL_MS = 10 * 60 * 1000L
    private const val ATTEMPTS = 4

    class Config(val repo: String, val token: String, val auto: Boolean)

    private val main = Handler(Looper.getMainLooper())
    private val busy = AtomicBoolean(false)

    @Volatile
    private var lastAuto = 0L

    // Папка noBackup: токен не должен уезжать в резервную копию.
    private fun file(context: Context, name: String) = File(context.noBackupFilesDir, name)

    private fun readJson(context: Context, name: String): JSONObject? =
        runCatching { JSONObject(file(context, name).readText()) }.getOrNull()

    private fun writeJson(context: Context, name: String, json: JSONObject) {
        val target = file(context, name)
        val tmp = File(target.parentFile, "$name.tmp")
        tmp.writeText(json.toString())
        if (!tmp.renameTo(target)) {
            target.delete()
            tmp.renameTo(target)
        }
    }

    fun config(context: Context): Config {
        val o = readJson(context, CONFIG) ?: JSONObject()
        return Config(o.optString("repo"), o.optString("token"), o.optBoolean("auto", true))
    }

    fun setConfig(context: Context, repo: String, token: String, auto: Boolean) {
        val name = repo.trim().removePrefix("https://github.com/").removeSuffix("/").removeSuffix(".git")
        writeJson(context, CONFIG, JSONObject().put("repo", name).put("token", token.trim()).put("auto", auto))
    }

    /** Итог последней синхронизации для экрана. */
    fun lastStatus(context: Context): String =
        runCatching { file(context, "sync_status.txt").readText() }.getOrDefault("Ещё не синхронизировалось.")

    /** Тихая синхронизация при показе и скрытии клавиатуры, не чаще раза в 10 минут. */
    fun auto(context: Context) {
        val now = System.currentTimeMillis()
        if (now - lastAuto < AUTO_INTERVAL_MS) return
        val c = config(context)
        if (!c.auto || c.repo.isEmpty() || c.token.isEmpty()) return
        lastAuto = now
        run(context) {}
    }

    /** Синхронизировать сейчас. [done] вызывается в главном потоке с текстом итога. */
    fun run(context: Context, done: (String) -> Unit) {
        val app = context.applicationContext
        val c = config(app)
        if (c.repo.isEmpty() || c.token.isEmpty()) {
            done("Укажите репозиторий и токен.")
            return
        }
        if (!busy.compareAndSet(false, true)) {
            done("Синхронизация уже идёт.")
            return
        }
        Thread {
            val time = SimpleDateFormat("dd.MM HH:mm", Locale.US).format(Date())
            val result = try {
                sync(app, c)
                "$time — синхронизировано."
            } catch (e: Exception) {
                "$time — не удалось: ${e.message ?: e.javaClass.simpleName}"
            }
            runCatching { file(app, "sync_status.txt").writeText(result) }
            busy.set(false)
            main.post { done(result) }
        }.start()
    }

    private fun sync(app: Context, c: Config) {
        // Слова и настройки не должны оказаться в открытом репозитории.
        val (code, info) = request(c, "GET", "")
        check(code, info)
        if (!JSONObject(info).optBoolean("private")) error("репозиторий открытый, нужен приватный (private)")

        repeat(ATTEMPTS) {
            val (remote, sha) = download(c)
            // Нет файла или сменили репозиторий — base пустой: ничего не удаляется, только объединяется.
            val stored = readJson(app, BASE)
            val base = if (remote != null && stored?.optString("repo") == c.repo) decode(stored) else SyncState()
            val snapshot = onMain(app) { collect(app) }
            val merged = SyncMerge.merge(base, snapshot, remote ?: SyncState())
            if (merged != remote && !upload(c, merged, sha)) return@repeat
            onMain(app) {
                // Пока шла отправка, на устройстве могли что-то набрать — сливаем ещё раз.
                val mixed = SyncMerge.merge(snapshot, collect(app), merged)
                apply(app, mixed)
                // Что не поместилось или неизвестно этой версии, в base не пишем: иначе это сочлось бы удалением.
                val here = collect(app)
                val agreed = SyncState(
                    merged.words.filterKeys { it in here.words },
                    merged.templates.filter { it in here.templates },
                    merged.prompts.filterKeys { it in here.prompts },
                    merged.settings.filterKeys { it in here.settings },
                )
                writeJson(app, BASE, encode(agreed).put("repo", c.repo))
            }
            return
        }
        error("другое устройство постоянно меняет файл, повторите позже")
    }

    /** Выполнить в главном потоке после загрузки личного словаря и дождаться результата. */
    private fun <T> onMain(app: Context, block: () -> T): T {
        val latch = java.util.concurrent.CountDownLatch(1)
        var result: Result<T>? = null
        UserWords.whenLoaded(app) {
            result = runCatching(block)
            latch.countDown()
        }
        latch.await()
        return result!!.getOrThrow()
    }

    private fun collect(app: Context): SyncState {
        val words = LinkedHashMap<String, Int>()
        for (lang in UserWords.LANGS) {
            for (line in Native.userDictText(lang).orEmpty().lineSequence()) {
                val parts = line.split('\t')
                val count = parts.getOrNull(1)?.trim()?.toIntOrNull() ?: continue
                words["$lang\t${parts[0]}"] = count
            }
        }
        val prompts = LinkedHashMap<String, String>()
        for (item in Prompts.items) {
            val text = Prompts.get(app, item.key)
            if (text != item.default) prompts[item.key] = text
        }
        return SyncState(words, TemplateStore(app).snapshot(), prompts, Prefs.syncSnapshot(app))
    }

    private fun apply(app: Context, state: SyncState) {
        val now = collect(app)
        if (state.words != now.words) {
            for (lang in UserWords.LANGS) {
                val prefix = "$lang\t"
                val text = state.words.entries
                    .filter { it.key.startsWith(prefix) }
                    .sortedByDescending { it.value }
                    .take(UserWords.MAX_PER_LANG)
                    .joinToString("") { "${it.key.removePrefix(prefix)}\t${it.value}\n" }
                UserWords.replace(app, lang, text)
            }
        }
        if (state.templates != now.templates && !TemplateStore(app).replaceAll(state.templates)) {
            error("не удалось сохранить шаблоны")
        }
        for (item in Prompts.items) {
            val value = state.prompts[item.key] ?: item.default
            if (value != Prompts.get(app, item.key)) Prompts.set(app, item.key, value)
        }
        Prefs.syncApply(app, state.settings)
    }

    private fun encode(s: SyncState): JSONObject {
        val words = JSONObject()
        for ((k, v) in s.words) words.put(k, v)
        return JSONObject()
            .put("v", 1)
            .put("words", words)
            .put("templates", JSONArray(s.templates))
            .put("prompts", JSONObject(s.prompts))
            .put("settings", JSONObject(s.settings))
    }

    // Обязательные поля читаются строго: испорченный файл — ошибка, а не «всё удалено».
    private fun decode(o: JSONObject): SyncState {
        if (o.getInt("v") != 1) error("файл записан более новой версией клавиатуры, обновите её")
        fun strings(j: JSONObject) = j.keys().asSequence().associateWith { j.getString(it) }
        val words = o.getJSONObject("words")
        val templates = o.getJSONArray("templates")
        return SyncState(
            words.keys().asSequence().associateWith { words.getInt(it) },
            List(templates.length()) { templates.getString(it) },
            strings(o.getJSONObject("prompts")),
            strings(o.getJSONObject("settings")),
        )
    }

    /** Состояние из репозитория и sha файла; `null` — файла ещё нет. */
    private fun download(c: Config): Pair<SyncState?, String?> {
        val (code, body) = request(c, "GET", "/contents/$PATH")
        if (code == 404) return null to null
        check(code, body)
        var json = JSONObject(body)
        val sha = json.getString("sha")
        // Файлы больше 1 МБ GitHub отдаёт только как blob.
        if (json.optString("encoding") != "base64") {
            val blob = request(c, "GET", "/git/blobs/$sha")
            check(blob.first, blob.second)
            json = JSONObject(blob.second)
        }
        val text = String(Base64.decode(json.getString("content"), Base64.DEFAULT), Charsets.UTF_8)
        return decode(JSONObject(text)) to sha
    }

    /** `false` — файл успели изменить, нужно слить заново. */
    private fun upload(c: Config, state: SyncState, sha: String?): Boolean {
        val content = Base64.encodeToString(encode(state).toString().toByteArray(Charsets.UTF_8), Base64.NO_WRAP)
        val body = JSONObject().put("message", "swipeglide sync").put("content", content)
        if (sha != null) body.put("sha", sha)
        val (code, answer) = request(c, "PUT", "/contents/$PATH", body.toString())
        if (code == 409 || code == 422) return false
        check(code, answer)
        return true
    }

    private fun check(code: Int, body: String) {
        if (code == 200 || code == 201) return
        val why = when (code) {
            401 -> "токен неверный или истёк"
            403 -> "нет прав: токену нужно Contents — Read and write"
            404 -> "репозиторий не найден или токен не даёт к нему доступа"
            else -> runCatching { JSONObject(body).optString("message") }.getOrDefault("")
        }
        error("GitHub $code: $why")
    }

    private fun request(c: Config, method: String, path: String, body: String? = null): Pair<Int, String> {
        val http = URL("https://api.github.com/repos/${c.repo}$path").openConnection() as HttpURLConnection
        try {
            http.requestMethod = method
            http.connectTimeout = 15_000
            http.readTimeout = 30_000
            http.useCaches = false
            http.setRequestProperty("User-Agent", "SwipeGlide-sync")
            http.setRequestProperty("Accept", "application/vnd.github+json")
            http.setRequestProperty("Authorization", "Bearer ${c.token}")
            if (body != null) {
                http.doOutput = true
                http.outputStream.use { it.write(body.toByteArray(Charsets.UTF_8)) }
            }
            val code = http.responseCode
            val stream = if (code < 400) http.inputStream else http.errorStream
            return code to (stream?.bufferedReader()?.use { it.readText() }.orEmpty())
        } finally {
            http.disconnect()
        }
    }
}
