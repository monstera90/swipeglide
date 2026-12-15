package com.swipeglide

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * Самообновление с GitHub Releases: берёт последний релиз репозитория (его публикует workflow
 * .github/workflows/android.yml), сравнивает номер сборки с установленным и, если релиз новее,
 * скачивает APK прямо в сессию системного установщика. Подпись у всех сборок одна (общий keystore),
 * поэтому система ставит новую версию поверх старой; последнее слово — за подтверждением пользователя.
 * Работает и из экрана настроек (тихая проверка), и из сервиса клавиатуры (кнопка в меню): итог
 * проверки уходит в [report], который вызывается в главном потоке.
 */
class Updater(context: Context, private val report: (String) -> Unit) {

    private val ctx: Context = context.applicationContext
    private val main = Handler(Looper.getMainLooper())

    private class Release(val code: Int, val name: String, val apkUrl: String)

    @Volatile
    private var busy = false

    /** manual = true: нажата кнопка в меню клавиатуры (показываем всё, ведём в настройки разрешения); false: тихая проверка при открытии настроек. */
    fun check(manual: Boolean) {
        if (busy) return
        if (BuildConfig.GITHUB_REPO.isEmpty()) {
            if (manual) status("Обновления не настроены: в сборке нет адреса репозитория.")
            return
        }
        busy = true
        if (manual) status("Проверяю обновления…")
        Thread {
            try {
                run(manual)
            } catch (e: Exception) {
                status(if (manual) "Не удалось обновиться: ${e.message ?: e.javaClass.simpleName}" else "")
            } finally {
                busy = false
            }
        }.start()
    }

    private fun run(manual: Boolean) {
        val rel = latest()
        if (rel.code <= BuildConfig.VERSION_CODE) {
            // В меню клавиатуры (manual) это короткий тост сверху; на экране настроек — строка статуса с версией.
            status(if (manual) "Обновлений нет" else "Установлена последняя версия ${BuildConfig.VERSION_NAME}.")
            return
        }
        if (!canInstall()) {
            status("Доступна ${rel.name}. Разрешите этому приложению установку и нажмите «Проверить обновления» ещё раз.")
            if (manual) main.post { openInstallPermission() }
            return
        }
        status("Скачиваю ${rel.name}…")
        install(rel)
        status("${rel.name} скачана: подтвердите установку в окне системы.")
    }

    private fun latest(): Release {
        val c = open("https://api.github.com/repos/${BuildConfig.GITHUB_REPO}/releases/latest")
        c.setRequestProperty("Accept", "application/vnd.github+json")
        try {
            if (c.responseCode != 200) error("GitHub ответил ${c.responseCode}")
            val json = JSONObject(c.inputStream.bufferedReader().use { it.readText() })
            val tag = json.optString("tag_name")
            val code = Regex("versionCode (\\d+)").find(json.optString("body"))?.groupValues?.get(1)?.toIntOrNull()
                ?: Regex("-b(\\d+)$").find(tag)?.groupValues?.get(1)?.toIntOrNull()
                ?: error("в релизе не указан номер сборки")
            val assets = json.optJSONArray("assets") ?: error("в релизе нет файлов")
            var url: String? = null
            for (i in 0 until assets.length()) {
                val a = assets.getJSONObject(i)
                if (a.optString("name").endsWith(".apk")) {
                    url = a.optString("browser_download_url")
                    break
                }
            }
            return Release(code, json.optString("name", tag), url ?: error("в релизе нет APK"))
        } finally {
            c.disconnect()
        }
    }

    private fun install(rel: Release) {
        val installer = ctx.packageManager.packageInstaller
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
        params.setAppPackageName(ctx.packageName)
        if (Build.VERSION.SDK_INT >= 31) {
            // Если установщик — это само приложение, Android 12+ может обновить без лишнего окна.
            params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
        }
        val id = installer.createSession(params)
        val session = installer.openSession(id)
        try {
            val c = open(rel.apkUrl)
            try {
                if (c.responseCode != 200) error("скачивание: GitHub ответил ${c.responseCode}")
                session.openWrite("SwipeGlide.apk", 0, c.contentLengthLong).use { out ->
                    c.inputStream.use { it.copyTo(out) }
                    session.fsync(out)
                }
            } finally {
                c.disconnect()
            }
            val flags = PendingIntent.FLAG_UPDATE_CURRENT or
                (if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0)
            val result = PendingIntent.getBroadcast(ctx, id, Intent(ctx, UpdateReceiver::class.java), flags)
            session.commit(result.intentSender)
        } catch (e: Exception) {
            session.abandon()
            throw e
        } finally {
            session.close()
        }
    }

    private fun canInstall(): Boolean =
        Build.VERSION.SDK_INT < 26 || ctx.packageManager.canRequestPackageInstalls()

    private fun openInstallPermission() {
        // Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES
        val intent = Intent(
            "android.settings.MANAGE_UNKNOWN_APP_SOURCES",
            Uri.parse("package:${ctx.packageName}"),
        ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        ctx.startActivity(intent)
    }

    private fun open(url: String): HttpURLConnection {
        val c = URL(url).openConnection() as HttpURLConnection
        c.connectTimeout = 15_000
        c.readTimeout = 30_000
        c.setRequestProperty("User-Agent", "SwipeGlide-updater")
        return c
    }

    private fun status(text: String) {
        main.post { report(text) }
    }
}
