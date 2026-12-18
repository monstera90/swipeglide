package com.swipeglide
// Версия: 1.16 (18.12)

import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import android.content.SharedPreferences

/** Настройки клавиатуры в SharedPreferences: язык, автоматический пробел после свайпа, запоминание слов, плавающий режим, цвет, высота;
 *  отдельно — показ ярлыка приложения (хранится в состоянии компонента, а не в SharedPreferences). */
object Prefs {
    private const val FILE = "swipeglide"
    const val AI_CPU = 0
    const val AI_NPU = 2
    const val AI_AUTO = 3

    private const val KEY_LANG = "lang"
    private const val KEY_AUTO_SPACE = "auto_space"
    private const val KEY_LEARN_WORDS = "learn_words"
    private const val KEY_FLOATING = "floating"
    private const val KEY_FLOAT_X = "float_x"
    private const val KEY_FLOAT_Y = "float_y"
    private const val KEY_SCALE = "height_scale"
    const val KEY_COLOR = "color"

    /** Цвет клавиатуры (ARGB), 0 — стандартный. */
    fun color(context: Context): Int =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getInt(KEY_COLOR, 0)

    fun setColor(context: Context, color: Int) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putInt(KEY_COLOR, color).apply()
    }

    /** Высота клавиатуры, тысячные доли (1000 — стандартная). Меняется хвостиком над клавиатурой (кнопка в меню). */
    fun scale(context: Context): Int =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getInt(KEY_SCALE, 1000)

    fun setScale(context: Context, permille: Int) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putInt(KEY_SCALE, permille).apply()
    }

    /** Следить за изменением настроек. Слушателя должен хранить вызывающий. */
    fun listen(context: Context, listener: SharedPreferences.OnSharedPreferenceChangeListener) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).registerOnSharedPreferenceChangeListener(listener)
    }

    fun unlisten(context: Context, listener: SharedPreferences.OnSharedPreferenceChangeListener) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).unregisterOnSharedPreferenceChangeListener(listener)
    }

    /** Код языка как в Rust (layout::Lang::code): 0 — русский (по умолчанию), 1 — English. */
    fun lang(context: Context): Int =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getInt(KEY_LANG, 0)

    fun setLang(context: Context, code: Int) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putInt(KEY_LANG, code).apply()
    }

    /** Ставить пробел после слова, введённого свайпом. По умолчанию включено. */
    fun autoSpace(context: Context): Boolean =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getBoolean(KEY_AUTO_SPACE, true)

    fun setAutoSpace(context: Context, enabled: Boolean) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putBoolean(KEY_AUTO_SPACE, enabled).apply()
    }

    /** Запоминать набранные по буквам слова в личный словарь. По умолчанию включено. */
    fun learnWords(context: Context): Boolean =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getBoolean(KEY_LEARN_WORDS, true)

    fun setLearnWords(context: Context, enabled: Boolean) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putBoolean(KEY_LEARN_WORDS, enabled).apply()
    }

    /** Дополнительный ряд кнопок клавиатуры (на нём функции нейросети). По умолчанию выключен. */
    fun extraRow(context: Context): Boolean =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getBoolean("extra_row", false)

    fun setExtraRow(context: Context, enabled: Boolean) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putBoolean("extra_row", enabled).apply()
    }

    /** Где считать нейросеть: [AI_CPU] — CPU (работает везде), 1 — GPU, [AI_NPU] — NPU, [AI_AUTO] — сначала CPU, GPU грузится в фоне.
     *  Прежняя галочка «на GPU» читается как 1. */
    fun aiBackend(context: Context): Int {
        val p = context.getSharedPreferences(FILE, Context.MODE_PRIVATE)
        if (p.contains("ai_backend")) return p.getInt("ai_backend", 0).coerceIn(0, AI_AUTO)
        return if (p.getBoolean("ai_gpu", false)) 1 else 0
    }

    /** Выбрать, где считать. Прошлый статус и отметка о сбое NPU сбрасываются: после смены режима всё пробуется заново. */
    fun setAiBackend(context: Context, value: Int) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit()
            .putInt("ai_backend", value).putBoolean("ai_gpu", value == 1)
            .putString("ai_gpu_status", "").putBoolean("ai_npu_guard", false).remove("ai_npu_probe").apply()
        // С включением GPU или NPU время в памяти становится 5 минут; выбор, сделанный на CPU, остаётся нетронутым.
        if (value != 0) setAiInt(context, "ai_idle_gpu", 5)
    }

    fun aiGpu(context: Context): Boolean = aiBackend(context) == 1

    fun aiNpu(context: Context): Boolean = aiBackend(context) == AI_NPU

    /** Отметка «проверка NPU в отдельном процессе пройдена» для этой модели и этой версии приложения (пусто — не проходила). */
    fun npuProbeOk(context: Context): String =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getString("ai_npu_probe", "") ?: ""

    fun setNpuProbeOk(context: Context, signature: String) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putString("ai_npu_probe", signature).apply()
    }

    /** Чем кончился последний запуск модели на GPU или NPU: «ok» — считает на нём, иначе причина отказа; пусто — ещё не пробовали. */
    fun aiAccelStatus(context: Context): String =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getString("ai_gpu_status", "") ?: ""

    fun setAiAccelStatus(context: Context, status: String) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putString("ai_gpu_status", status).apply()
    }

    /**
     * Сторож запуска NPU: драйвер NPU на части телефонов обрывает весь процесс (SIGSEGV), и это не перехватить.
     * Перед запуском ставится «true» (синхронно, `commit`), после — «false»; если при следующем запуске там «true»,
     * значит процесс умер на NPU, и его больше не пробуем, пока пользователь сам не выберет NPU заново.
     */
    fun npuGuard(context: Context): Boolean =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getBoolean("ai_npu_guard", false)

    fun setNpuGuard(context: Context, started: Boolean) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putBoolean("ai_npu_guard", started).commit()
    }

    /** Стиль нейросети: 0 — как у автора, 1 — разговорный, 2 — официальный, 3 — литературный. */
    fun aiStyle(context: Context): Int = aiInt(context, "ai_style", 0)
    fun setAiStyle(context: Context, value: Int) = setAiInt(context, "ai_style", value)

    /** Длина продолжения: 0 — закончить фразу, 1 — и ещё предложение, 2 — абзац. */
    fun aiLength(context: Context): Int = aiInt(context, "ai_length", 1)
    fun setAiLength(context: Context, value: Int) = setAiInt(context, "ai_length", value)

    /** Характер продолжения: 0 — предсказуемо, 1 — обычно, 2 — смелее. */
    fun aiCreativity(context: Context): Int = aiInt(context, "ai_creativity", 1)
    fun setAiCreativity(context: Context, value: Int) = setAiInt(context, "ai_creativity", value)

    /** Сколько минут простоя модель остаётся в памяти. */
    fun aiIdleMinutes(context: Context): Int = aiInt(context, "ai_idle", 1)
    fun setAiIdleMinutes(context: Context, value: Int) = setAiInt(context, "ai_idle", value)

    /** Сколько минут простоя модель остаётся в памяти на GPU или NPU (не меньше 5: загрузка на них дорогая). */
    fun aiIdleGpuMinutes(context: Context): Int = aiInt(context, "ai_idle_gpu", 5).coerceAtLeast(5)
    fun setAiIdleGpuMinutes(context: Context, value: Int) = setAiInt(context, "ai_idle_gpu", value)

    /** Время в памяти, которое действует сейчас: своё для GPU и NPU, пока они включены, иначе выбранное для CPU. */
    fun aiIdleActive(context: Context): Int =
        if (aiBackend(context) != 0) aiIdleGpuMinutes(context) else aiIdleMinutes(context)

    private fun aiInt(context: Context, key: String, default: Int): Int =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getInt(key, default)

    private fun setAiInt(context: Context, key: String, value: Int) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putInt(key, value).apply()
    }

    // Только то, что имеет смысл на любом устройстве: без языка, высоты, плавающего режима и GPU.
    private val SYNC_BOOLEANS = listOf(KEY_AUTO_SPACE, KEY_LEARN_WORDS, "extra_row")
    private val SYNC_INTS = listOf(KEY_COLOR, "ai_style", "ai_length", "ai_creativity", "ai_idle")

    /** Настройки для синхронизации: только те, что пользователь хоть раз менял. */
    fun syncSnapshot(context: Context): Map<String, String> {
        val p = context.getSharedPreferences(FILE, Context.MODE_PRIVATE)
        val out = LinkedHashMap<String, String>()
        for (key in SYNC_BOOLEANS) if (p.contains(key)) out[key] = p.getBoolean(key, false).toString()
        for (key in SYNC_INTS) if (p.contains(key)) out[key] = p.getInt(key, 0).toString()
        return out
    }

    /** Записать пришедшие настройки; незнакомые ключи пропускаются. */
    fun syncApply(context: Context, values: Map<String, String>) {
        val edit = context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit()
        for (key in SYNC_BOOLEANS) values[key]?.let { edit.putBoolean(key, it == "true") }
        for (key in SYNC_INTS) values[key]?.toIntOrNull()?.let { edit.putInt(key, it) }
        edit.apply()
    }

    /** Компонент-ярлык: activity-alias с LAUNCHER в AndroidManifest.xml. */
    private fun launcherAlias(context: Context) =
        ComponentName(context.packageName, "com.swipeglide.LauncherAlias")

    /**
     * Показан ли ярлык приложения в списке программ. По умолчанию показан.
     * Источник правды — само состояние alias в системе: при переустановке оно сбрасывается вместе с приложением.
     */
    fun showIcon(context: Context): Boolean =
        context.packageManager.getComponentEnabledSetting(launcherAlias(context)) !=
            PackageManager.COMPONENT_ENABLED_STATE_DISABLED

    /** Показать или скрыть ярлык приложения. Приложение при этом не закрывается (DONT_KILL_APP). */
    fun setShowIcon(context: Context, enabled: Boolean) {
        val state = if (enabled) PackageManager.COMPONENT_ENABLED_STATE_ENABLED
        else PackageManager.COMPONENT_ENABLED_STATE_DISABLED
        context.packageManager.setComponentEnabledSetting(launcherAlias(context), state, PackageManager.DONT_KILL_APP)
    }

    /** Плавающий режим клавиатуры (кнопка в меню настроек на раскладке знаков). По умолчанию выключен. */
    fun floating(context: Context): Boolean =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getBoolean(KEY_FLOATING, false)

    fun setFloating(context: Context, enabled: Boolean) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putBoolean(KEY_FLOATING, enabled).apply()
    }

    /** Положение плавающей панели по горизонтали, тысячные доли свободного места (500 — по центру). */
    fun floatX(context: Context): Int =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getInt(KEY_FLOAT_X, 500)

    /** Положение плавающей панели по вертикали, тысячные доли свободного места (1000 — внизу). */
    fun floatY(context: Context): Int =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getInt(KEY_FLOAT_Y, 1000)

    fun setFloatPos(context: Context, x: Int, y: Int) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit()
            .putInt(KEY_FLOAT_X, x).putInt(KEY_FLOAT_Y, y).apply()
    }
}
