package com.swipeglide
// Версия: 1.2 (19.12)

import android.content.Context
import android.os.Build
import java.io.File

/**
 * Что известно про NPU этого телефона и что для него есть в приложении. Только подсказки для экрана «Нейросеть»:
 * решает, заведётся ли NPU, сам движок (LiteRT-LM), а отказ он возвращает ошибкой.
 *
 * Для NPU нужны три вещи: SoC с поддержкой в LiteRT (у POCO X6 Pro — Dimensity 8300 Ultra, MT6897), библиотека
 * `libLiteRtDispatch_MediaTek.so` рядом с приложением и модель .litertlm, заранее скомпилированная именно под этот SoC.
 */
object NpuSupport {
    /** Имя библиотеки, через которую LiteRT говорит с NPU MediaTek (приходит из litert-npu-runtime-mediatek). */
    const val DISPATCH_LIB = "libLiteRtDispatch_MediaTek.so"

    /** SoC, для которых LiteRT заявляет поддержку NPU MediaTek. */
    private val SUPPORTED = mapOf(
        "MT6878" to "Dimensity 7300",
        "MT6897" to "Dimensity 8300",
        "MT6983" to "Dimensity 9000",
        "MT6985" to "Dimensity 9200",
        "MT6989" to "Dimensity 9300",
        "MT6991" to "Dimensity 9400",
    )

    /** Модель SoC как её отдаёт система (например, MT6897); пусто, если Android старше 12 или поле не заполнено. */
    fun socModel(): String =
        if (Build.VERSION.SDK_INT >= 31) Build.SOC_MODEL.orEmpty().trim() else ""

    fun isMediaTek(): Boolean {
        if (Build.VERSION.SDK_INT < 31) return Build.HARDWARE.lowercase().startsWith("mt")
        val maker = Build.SOC_MANUFACTURER.orEmpty().lowercase()
        return "mediatek" in maker || maker == "mtk"
    }

    /** Название SoC для показа: «MT6897 (Dimensity 8300)» или то, что сообщила система. */
    fun socTitle(): String {
        val model = socModel().ifEmpty { Build.HARDWARE.orEmpty() }
        val name = SUPPORTED[model.uppercase()]
        return if (name != null) "$model ($name)" else model.ifEmpty { "неизвестно" }
    }

    /** Библиотека NPU MediaTek действительно лежит в папке нативных библиотек приложения. */
    fun runtimeBundled(context: Context): Boolean =
        File(context.applicationInfo.nativeLibraryDir, DISPATCH_LIB).isFile

    /** Имя библиотеки-компилятора: по ней обычная модель компилируется под NPU прямо на телефоне. */
    const val COMPILER_LIB = "libLiteRtCompilerPlugin_MediaTek.so"

    /** Компилятор для NPU лежит среди нативных библиотек приложения. */
    fun compilerBundled(context: Context): Boolean =
        File(context.applicationInfo.nativeLibraryDir, COMPILER_LIB).isFile

    /** Имя файла модели похоже на модель, скомпилированную под NPU MediaTek. */
    fun looksLikeNpuModel(name: String): Boolean {
        val n = name.lowercase()
        return "mediatek" in n || "mt6" in n || "npu" in n
    }

    /** Строки-подсказки для экрана, когда выбран NPU: пустые, если всё на вид в порядке. */
    fun hints(context: Context, modelName: String): String {
        val lines = ArrayList<String>()
        lines += "Устройство: ${socTitle()}."
        if (!isMediaTek()) {
            lines += "Это не MediaTek: в приложение встроена поддержка только NPU MediaTek."
        } else if (socModel().uppercase() !in SUPPORTED) {
            lines += "Этого SoC нет в списке, для которого LiteRT заявляет поддержку NPU: может не завестись."
        }
        if (!runtimeBundled(context)) {
            lines += "Библиотека $DISPATCH_LIB не найдена среди нативных библиотек приложения: NPU не запустится."
        }
        if (!looksLikeNpuModel(modelName)) {
            lines += if (compilerBundled(context)) {
                "Имя «$modelName» не похоже на модель, скомпилированную под NPU заранее. Попробую скомпилировать на " +
                    "телефоне при первой загрузке: это может занять несколько минут и может не получиться."
            } else {
                "Имя «$modelName» не похоже на модель для NPU, а компилятора $COMPILER_LIB в приложении нет: нужен файл, " +
                    "скомпилированный заранее под ваш SoC (в имени обычно MediaTek_MT6897)."
            }
        }
        val megabytes = ModelStore.file(context).length() / 1_000_000
        if (!looksLikeNpuModel(modelName) && megabytes > 1500) {
            lines += "Модель очень большая ($megabytes МБ): компиляция такой модели на телефоне вряд ли завершится. " +
                "Для NPU лучше небольшая модель, скомпилированная заранее (Gemma 3 270M или 1B)."
        }
        return lines.joinToString("\n")
    }
}
