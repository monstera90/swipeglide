package com.swipeglide
// Версия: 2.5 (18.12)

import android.graphics.Canvas

/**
 * Мост в Rust-библиотеку libswipeglide.so (исходники — папка rust/).
 * Здесь только объявления: вся логика клавиатуры написана на Rust.
 */
object Native {
    init {
        System.loadLibrary("swipeglide")
    }

    // Клавиатура
    @JvmStatic external fun attach(service: Any, view: Any, density: Float, sp: Float)
    @JvmStatic external fun height(): Int
    @JvmStatic external fun setInset(inset: Int): Boolean
    @JvmStatic external fun resize(width: Int, height: Int)
    @JvmStatic external fun reset(imeOptions: Int)

    /** Повторный запуск ввода в том же поле: как [reset], но открытое меню настроек остаётся открытым. */
    @JvmStatic external fun restart(imeOptions: Int)

    /** Язык раскладки: код как в Rust (0 — русский, 1 — English). true — раскладка изменилась. */
    @JvmStatic external fun setLang(code: Int): Boolean

    /** Дополнительный ряд кнопок над клавиатурой. true — высота изменилась. */
    @JvmStatic external fun setExtraRow(enabled: Boolean): Boolean

    /** Стиль нейросети (Prefs.aiStyle) для подписи кнопки дополнительного ряда. */
    @JvmStatic external fun setAiStyle(style: Int)

    /** Загруженные модели нейросети для подписи крайней кнопки ряда: номер выбранной (с нуля) и сколько их. */
    @JvmStatic external fun setModel(index: Int, count: Int)

    // Включённое оформление текста (биты), для подсветки кнопок.
    @JvmStatic external fun setFormat(mask: Int)

    /** Ставить ли пробел после слова, введённого свайпом (настройка «Ставить пробел автоматически»). */
    @JvmStatic external fun setAutoSpace(enabled: Boolean)

    /** Плавающий режим клавиатуры (настройка из Prefs; дальше его меняет кнопка в меню настроек). true — режим изменился. */
    @JvmStatic external fun setFloating(enabled: Boolean): Boolean

    /** Положение плавающей панели, тысячные доли свободного места (x: 0 — слева, y: 0 — сверху). true — изменилось. */
    @JvmStatic external fun setFloatPos(x: Int, y: Int): Boolean

    /** Высота экрана в px: от неё зависит высота окна клавиатуры в плавающем режиме. true — высоту надо пересчитать. */
    @JvmStatic external fun setScreenHeight(px: Int): Boolean

    /** Сохранённая высота клавиатуры, тысячные доли (1000 — стандартная; меняется хвостиком над клавиатурой). true — высота изменилась. */
    @JvmStatic external fun setScale(permille: Int): Boolean

    /** Где окно клавиатуры на экране по вертикали (rawY − y касания), px: окно меняет высоту, и палец считается в координатах экрана. */
    @JvmStatic external fun setScreenOffset(dy: Float)

    /** Граница области касания хвостика изменения размера в px: 0 — left, 1 — top, 2 — right, 3 — bottom; −1 — хвостика нет. */
    @JvmStatic external fun tailBound(side: Int): Int

    /** Граница плавающей панели в px: 0 — left, 1 — top, 2 — right, 3 — bottom; −1 — режим выключен. */
    @JvmStatic external fun panelBound(side: Int): Int

    /** Словарь языка из текста файла dict/<язык>.txt. Возвращает число слов (0 — ошибка). */
    @JvmStatic external fun dictLoad(lang: Int, text: String): Int

    /** Личный словарь языка из текста файла user_words_<язык>.txt. Возвращает число слов. */
    @JvmStatic external fun userDictLoad(lang: Int, text: String): Int

    /** Текст личного словаря языка для сохранения в файл (пустая строка — слов нет). */
    @JvmStatic external fun userDictText(lang: Int): String?

    /** Забыть одно личное слово языка в памяти. true — слово было. */
    @JvmStatic external fun userDictRemove(lang: Int, word: String): Boolean

    /** Забыть все личные слова в памяти. */
    @JvmStatic external fun userDictClear()

    /** Запоминать ли набранные слова в текущем поле. */
    @JvmStatic external fun setLearning(enabled: Boolean)
    @JvmStatic external fun draw(canvas: Canvas)

    /** action: 0 down, 1 up, 2 move, 3 cancel. Результат: бит 0 — перерисовать, бит 1 — запустить таймер,
     *  бит 2 — панель перетащили или изменилась высота окна: пересчитать размер и область касаний. */
    @JvmStatic external fun touch(action: Int, id: Int, x: Float, y: Float, time: Long): Int

    /** true — таймер повтора нужен и дальше. */
    @JvmStatic external fun tick(now: Long): Boolean

    // Буфер обмена в меню: записи (текст, картинки) хранит ClipboardStore, Rust знает их число и места карточек.
    /** Сколько записей в буфере (0…10). true — число изменилось, панель надо перерисовать. */
    @JvmStatic external fun setClipCount(count: Int): Boolean

    /** Открыта ли панель буфера обмена. */
    @JvmStatic external fun clipOpen(): Boolean

    /** Граница карточки записи index в px: side 0 — left, 1 — top, 2 — right, 3 — bottom; index < 0 — вся панель. −1 — нет. */
    @JvmStatic external fun clipCard(index: Int, side: Int): Int

    /** Закрыть панель буфера обмена или шаблонов: клавиатура возвращается к буквам, ничего не вставляется. true — панель была открыта. */
    @JvmStatic external fun closePanels(): Boolean

    /** Цвет подписей клавиатуры (ARGB): им рисуется текст записей. */
    @JvmStatic external fun clipInk(): Int

    // Шаблоны сообщений в меню: тексты хранит TemplateStore, Rust знает их число и места карточек.
    /** Сколько шаблонов сохранено (0…10). true — число изменилось, панель надо перерисовать. */
    @JvmStatic external fun setTmplCount(count: Int): Boolean

    /** Открыта ли панель шаблонов. */
    @JvmStatic external fun tmplOpen(): Boolean

    /** Для полосы прокрутки панели шаблонов: 0 — первый видимый ряд карточек, 1 — всего рядов, 2 — сколько рядов видно сразу. */
    @JvmStatic external fun tmplScroll(what: Int): Int

    /** Граница карточки шаблона index в px: side 0 — left, 1 — top, 2 — right, 3 — bottom; index < 0 — вся панель. −1 — нет. */
    @JvmStatic external fun tmplCard(index: Int, side: Int): Int

    // Цвет (0 — стандартный)
    @JvmStatic external fun setColor(color: Int)
    @JvmStatic external fun isLight(color: Int): Boolean

    // Выбор цвета (ColorPickerView). Часть палитры: 0 — мимо, 1 — бегунок, 2 — круг.
    @JvmStatic external fun pickerSet(color: Int)
    @JvmStatic external fun pickerHit(x: Float, y: Float, height: Float): Int
    @JvmStatic external fun pickerMove(part: Int, x: Float, y: Float, height: Float): Int
    @JvmStatic external fun pickerPixels(width: Int, height: Int): IntArray

    // Экран-помощник
    @JvmStatic external fun settingsCreate(activity: Any)
    @JvmStatic external fun settingsClick(activity: Any, id: Int)
}
