package com.swipeglide
// Версия: 1.0 (18.12)

import android.app.ActivityManager
import android.content.Context
import android.os.Build
import java.io.File
import java.io.InputStream
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Отчёт об отказе NPU: что за устройство и прошивка, какие библиотеки есть, что записала система о гибели процесса
 * проверки (на Android 12+ там запись о падении с цепочкой вызовов), последние строки журнала приложения.
 * Собирается в [NpuProbe] при любом отказе, лежит в файле во внутренней папке и показывается на экране «Нейросеть»
 * кнопками «Поделиться» и «Скопировать». Собирает только сведения об устройстве и самом приложении; текст пользователя в отчёт не попадает.
 */
object NpuCrashReport {
    private const val FILE = "npu-crash-report.txt"
    private const val TOMBSTONE = "npu-tombstone.pb"
    private const val MAX_CHARS = 80_000

    /** Версии, под которые собрано приложение (при смене зависимостей в app/build.gradle.kts поправьте и здесь). */
    private const val VERSIONS = "litertlm-android 0.16.1, litert-npu-runtime-mediatek 2.3.2"

    /** Адаптеры NeuroPilot, которые ищет диспетчер LiteRT. */
    private val ADAPTERS = listOf(
        "libneuron_adapter_mgvi.so", "libneuron_adapter.so", "libneuronusdk_adapter.mtk.so",
        "libneuronusdk_adapter.8.mtk.so", "libneuronusdk_adapter.9.mtk.so", "libneuronusdk_adapter.10.mtk.so",
        "libneuron_sys_util.mtk.so",
    )

    private val SYSTEM_DIRS = listOf("/vendor/lib64", "/system/lib64", "/system_ext/lib64", "/odm/lib64", "/vendor/lib64/hw")

    fun file(context: Context): File = File(context.filesDir, FILE)

    fun exists(context: Context): Boolean = file(context).isFile

    fun read(context: Context): String = runCatching { file(context).readText() }.getOrDefault("")

    /** Собрать и сохранить отчёт; блокирующий вызов (журнал и системные свойства читаются командами). */
    fun save(context: Context, problem: String, modelPath: String, since: Long) {
        val text = runCatching { build(context, problem, modelPath, since) }
            .getOrElse { "Не удалось собрать отчёт полностью: ${it.javaClass.simpleName}: ${it.message}\nПричина: $problem" }
        runCatching { file(context).writeText(text.take(MAX_CHARS)) }
    }

    private fun build(context: Context, problem: String, modelPath: String, since: Long): String {
        val out = StringBuilder()
        fun section(title: String) { out.append("\n=== ").append(title).append(" ===\n") }

        val stamp = SimpleDateFormat("dd.MM.yyyy HH:mm:ss", Locale.US).format(Date())
        val version = runCatching { context.packageManager.getPackageInfo(context.packageName, 0).versionName }.getOrNull()
        out.append("swipeglide: отчёт об отказе NPU\n$stamp, приложение ${version ?: "?"}, $VERSIONS\n")
        out.append("Причина: $problem\n")

        section("Устройство")
        out.append("${Build.MANUFACTURER} ${Build.MODEL} (${Build.DEVICE}), Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})\n")
        out.append("Build.HARDWARE=${Build.HARDWARE}, Build.BOARD=${Build.BOARD}\n")
        if (Build.VERSION.SDK_INT >= 31) out.append("SOC_MANUFACTURER=${Build.SOC_MANUFACTURER}, SOC_MODEL=${Build.SOC_MODEL}\n")
        out.append("ABI: ${Build.SUPPORTED_ABIS.joinToString()}\n")
        out.append("Отпечаток: ${Build.FINGERPRINT}\n")

        section("Системные свойства (SoC, платформа, MediaTek)")
        out.append(properties()).append('\n')

        section("Модель")
        val model = File(modelPath)
        out.append("${model.name}, ${model.length() / 1_000_000} МБ\n")

        section("Библиотеки приложения (nativeLibraryDir)")
        val libDir = File(context.applicationInfo.nativeLibraryDir)
        val ours = libDir.listFiles()?.sortedBy { it.name }
        if (ours == null) out.append("папка недоступна: $libDir\n")
        else ours.forEach { out.append("${it.name}  ${it.length() / 1024} КБ\n") }

        section("Адаптеры NeuroPilot в системе")
        for (dir in SYSTEM_DIRS) {
            val names = File(dir).list()
            if (names == null) {
                out.append("$dir: список недоступен (доступ закрыт системой)\n")
                val found = ADAPTERS.filter { File(dir, it).exists() }
                if (found.isNotEmpty()) out.append("  но существуют: ${found.joinToString()}\n")
            } else {
                val hits = names.filter { n -> ADAPTERS.contains(n) || "neuron" in n || "apu" in n.lowercase() || "mtk" in n }
                out.append("$dir: ${if (hits.isEmpty()) "ничего подходящего" else hits.sorted().joinToString()}\n")
            }
        }

        section("Запись системы о гибели процесса проверки")
        out.append(exitInfo(context, since)).append('\n')

        section("Журнал приложения (последние строки)")
        out.append(logcat()).append('\n')
        return out.toString()
    }

    private fun run(vararg command: String): List<String> = runCatching {
        val process = ProcessBuilder(*command).redirectErrorStream(true).start()
        process.inputStream.bufferedReader().use { it.readLines() }
    }.getOrDefault(emptyList())

    private fun properties(): String {
        val keep = Regex("soc|chipname|platform|mediatek|mtk|neuron|apu|hardware|ro\\.product\\.(model|device|name)|build\\.version|miui|mi\\.os|fingerprint", RegexOption.IGNORE_CASE)
        val lines = run("getprop").filter { keep.containsMatchIn(it) }.take(150)
        return if (lines.isEmpty()) "getprop недоступен" else lines.joinToString("\n")
    }

    private fun logcat(): String {
        val lines = run("logcat", "-d", "-v", "time", "-t", "500")
        return if (lines.isEmpty()) "журнал недоступен" else lines.takeLast(400).joinToString("\n").take(50_000)
    }

    private fun exitInfo(context: Context, since: Long): String {
        if (Build.VERSION.SDK_INT < 30) return "доступно с Android 11"
        val manager = context.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
        val info = manager.getHistoricalProcessExitReasons(context.packageName, 0, 10)
            .firstOrNull { it.processName.endsWith(":npuprobe") && it.timestamp >= since }
            ?: return "записи о завершении процесса :npuprobe нет (процесс закончился штатно или система её не сохранила)"
        val sb = StringBuilder()
        sb.append("причина=${info.reason}, статус/сигнал=${info.status}, описание=${info.description}\n")
        sb.append("память: pss=${info.pss} КБ, rss=${info.rss} КБ\n")
        if (Build.VERSION.SDK_INT < 31) return sb.append("цепочка вызовов доступна с Android 12").toString()
        val bytes = runCatching { info.traceInputStream?.use { readLimited(it, 4_000_000) } }.getOrNull()
        if (bytes == null || bytes.isEmpty()) return sb.append("цепочки вызовов (tombstone) нет").toString()
        runCatching { File(context.filesDir, TOMBSTONE).writeBytes(bytes) }
        sb.append("tombstone: ${bytes.size} байт; ниже читаемые строки из него (библиотеки, функции, адреса):\n")
        sb.append(printableRuns(bytes).joinToString("\n"))
        return sb.toString()
    }

    private fun readLimited(stream: InputStream, limit: Int): ByteArray {
        val out = java.io.ByteArrayOutputStream()
        val buffer = ByteArray(64 * 1024)
        while (out.size() < limit) {
            val n = stream.read(buffer)
            if (n < 0) break
            out.write(buffer, 0, n)
        }
        return out.toByteArray()
    }

    /** Читаемые ASCII-строки из двоичного tombstone: так видны имена библиотек и функций, не разбирая формат. */
    private fun printableRuns(bytes: ByteArray, min: Int = 6, maxLines: Int = 250): List<String> {
        val result = LinkedHashSet<String>()
        val run = StringBuilder()
        fun flush() {
            if (run.length >= min) {
                val s = run.toString()
                val hexOnly = s.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }
                if (!hexOnly && s.any { it.isLetter() }) result.add(s.take(300))
            }
            run.setLength(0)
        }
        for (b in bytes) {
            val c = b.toInt() and 0xff
            if (c in 0x20..0x7e) run.append(c.toChar()) else flush()
            if (result.size >= maxLines) break
        }
        flush()
        return result.take(maxLines)
    }
}
