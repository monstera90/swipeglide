package com.swipeglide
// Версия: 1.1 (18.12)

import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.os.Build
import android.os.DeadObjectException
import android.os.IBinder
import android.os.Parcel
import android.os.Process
import android.os.RemoteException
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Клиент проверки NPU в отдельном процессе ([NpuProbeService]). Блокирующий: только из фонового потока.
 * Если драйвер NPU уронил процесс проверки, клавиатура жива и знает причину; если завис — процесс убивается по таймауту.
 */
object NpuProbe {
    /** Сколько ждать загрузки и пробного ответа: первая компиляция модели под NPU может идти долго. */
    private const val TIMEOUT_MINUTES = 10L

    /** Подпись «модель + версия приложения»: проверка проходит один раз, пока она не изменилась. */
    fun signature(context: Context, modelPath: String): String {
        val file = File(modelPath)
        val updated = runCatching { context.packageManager.getPackageInfo(context.packageName, 0).lastUpdateTime }.getOrDefault(0L)
        return "${file.name}|${file.length()}|${file.lastModified()}|$updated"
    }

    /** `null` — NPU завёлся и ответил; иначе причина отказа по-русски (и сохранён отчёт, см. [NpuCrashReport]). */
    fun run(context: Context, modelPath: String, cache: String): String? {
        val started = System.currentTimeMillis()
        val problem = probe(context, modelPath, cache, started) ?: return null
        NpuCrashReport.save(context.applicationContext, problem, modelPath, started)
        return problem
    }

    private fun probe(context: Context, modelPath: String, cache: String, started: Long): String? {
        val app = context.applicationContext
        val connected = CountDownLatch(1)
        var service: IBinder? = null
        val connection = object : ServiceConnection {
            override fun onServiceConnected(name: ComponentName?, binder: IBinder?) {
                service = binder
                connected.countDown()
            }

            override fun onServiceDisconnected(name: ComponentName?) {}

            override fun onNullBinding(name: ComponentName?) {
                connected.countDown()
            }
        }
        if (!app.bindService(Intent(app, NpuProbeService::class.java), connection, Context.BIND_AUTO_CREATE)) {
            return "не удалось запустить процесс проверки"
        }
        try {
            if (!connected.await(30, TimeUnit.SECONDS)) return "процесс проверки не запустился"
            val binder = service ?: return "процесс проверки не отвечает"
            val timedOut = AtomicBoolean(false)
            val finished = CountDownLatch(1)
            val data = Parcel.obtain()
            val reply = Parcel.obtain()
            try {
                // Сначала узнаём номер процесса, чтобы прибить его, если драйвер повиснет.
                val pidData = Parcel.obtain()
                val pidReply = Parcel.obtain()
                val pid = try {
                    binder.transact(NpuProbeService.CODE_PID, pidData, pidReply, 0)
                    pidReply.readInt()
                } finally {
                    pidData.recycle()
                    pidReply.recycle()
                }
                Thread {
                    if (!finished.await(TIMEOUT_MINUTES, TimeUnit.MINUTES)) {
                        timedOut.set(true)
                        Process.killProcess(pid)
                    }
                }.apply { isDaemon = true }.start()

                data.writeString(modelPath)
                data.writeString(cache)
                data.writeString(app.applicationInfo.nativeLibraryDir)
                try {
                    binder.transact(NpuProbeService.CODE_PROBE, data, reply, 0)
                    val answer = reply.readString().orEmpty()
                    return if (answer == "ok") null else answer.ifEmpty { "пустой ответ проверки" }
                } catch (e: DeadObjectException) {
                    return if (timedOut.get()) "NPU не ответил за $TIMEOUT_MINUTES мин, проверка прервана" else crashReason(app, started)
                } catch (e: RemoteException) {
                    return "связь с процессом проверки оборвалась: ${e.message}"
                } finally {
                    finished.countDown()
                }
            } finally {
                data.recycle()
                reply.recycle()
            }
        } catch (e: DeadObjectException) {
            return crashReason(app, started)
        } finally {
            runCatching { app.unbindService(connection) }
        }
    }

    /** Почему умер процесс проверки: на Android 11+ система хранит причину и номер сигнала. */
    private fun crashReason(context: Context, since: Long): String {
        if (Build.VERSION.SDK_INT >= 30) {
            Thread.sleep(400)
            val manager = context.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
            val info = manager.getHistoricalProcessExitReasons(context.packageName, 0, 10)
                .firstOrNull { it.processName.endsWith(":npuprobe") && it.timestamp >= since }
            if (info != null) {
                return when (info.reason) {
                    ApplicationExitInfo.REASON_CRASH_NATIVE ->
                        "драйвер NPU оборвал процесс (сбой в нативном коде, сигнал ${info.status})"
                    ApplicationExitInfo.REASON_LOW_MEMORY -> "процессу проверки не хватило памяти"
                    ApplicationExitInfo.REASON_CRASH -> "процесс проверки упал: ${info.description.orEmpty()}"
                    else -> "процесс проверки завершён системой (код ${info.reason}${info.description?.let { ", $it" }.orEmpty()})"
                }
            }
        }
        return "драйвер NPU оборвал процесс проверки"
    }
}
