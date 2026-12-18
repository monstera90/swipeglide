package com.swipeglide
// Версия: 4.8 (18.12)

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Intent
import android.content.SharedPreferences
import android.inputmethodservice.InputMethodService
import android.inputmethodservice.InputMethodService.Insets
import android.graphics.Color
import android.graphics.Rect
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.text.InputType
import android.view.KeyEvent
import android.view.View
import android.view.WindowInsetsController
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.ExtractedTextRequest
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputContentInfo

/**
 * Сервис клавиатуры — оболочка, которую система создаёт по имени из манифеста.
 * Логика в Rust; Rust вызывает отсюда [commit], [commitSpaced], [commitGlide], [deleteWord], [sendKey], [editorAction], [onLangChanged],
 * [wordBeforeCursor], [onUserWordsChanged],
 * [onFloatingChanged], [onFloatMoved], [openSettings], [openWords], [checkForUpdate], [onColorChanged], [onScaleChanged],
 * [onAiFix], [onAiContinue], [onAiRewrite], [onAiTask], [onAiEmoji], [onAiStyle], [onModelNext], [onClipPaste], [onClipDelete], [onClipClear], [onTemplatePaste], [onTemplateEdit], [onTemplateAdd] и [onFormat].
 *
 * Буфер обмена (кнопка «📋» в меню): сервис следит за системным буфером и запоминает последние 10 записей —
 * текст и картинки ([clipboard]); панель с карточками рисуют Rust и [ClipboardPanel].
 *
 * Шаблоны сообщений (кнопка «📝» в меню): свои тексты пользователя ([templates]), которые вставляются
 * одним нажатием; добавляются и правятся прямо в меню над клавиатурой ([PanelOverlay]), без отдельного экрана.
 *
 * Содержимое буфера обмена и шаблонов показывает [panels] — меню над клавиатурой в правой половине экрана.
 */
class SwipeGlideService : InputMethodService() {

    private var keyboard: KeyboardView? = null

    // Жирный, курсив, подчёркнутый, зачёркнутый: что включено и как это вставлять в поле.
    private val textFormat = TextFormat()

    // Все всплывающие сообщения клавиатуры — плашка вверху экрана, которую рисуем сами (см. TopToast).
    private val topToast by lazy { TopToast(this) }

    fun showToast(text: String, long: Boolean = true) = topToast.show(keyboard, text, long)

    // Проверка обновлений по кнопке в меню: итог каждого шага показывается всплывающим сообщением.
    private val updater by lazy {
        Updater(this) { text -> showToast(text) }
    }

    /** Буфер обмена клавиатуры: последние 10 записей (текст и картинки). */
    val clipboard: ClipboardStore by lazy { ClipboardStore(this) }

    /** Шаблоны сообщений (до 10 текстов, добавленных самим пользователем). */
    val templates: TemplateStore by lazy { TemplateStore(this) }

    /** Меню шаблонов и буфера обмена над клавиатурой (см. PanelOverlay). */
    val panels: PanelOverlay by lazy { PanelOverlay(this) }

    /**
     * Пока в меню правится шаблон, всё набранное уходит в его поле ([PanelOverlay.inputConnection]),
     * а не в приложение; потом — снова настоящее поле ввода.
     */
    override fun getCurrentInputConnection(): InputConnection? =
        panels.inputConnection ?: super.getCurrentInputConnection()

    /** Шаблоны изменились (правка в меню): Rust узнаёт их число, клавиатура перерисовывается. */
    fun templatesChanged() {
        Native.setTmplCount(templates.size())
        keyboard?.invalidate()
    }

    private val clipManager by lazy { getSystemService(ClipboardManager::class.java) }
    private val mainHandler = Handler(Looper.getMainLooper())

    // Адрес картинки, которую уже забрали из системного буфера (чтобы не читать её при каждом показе клавиатуры).
    private var lastImageUri: String? = null

    private val clipListener = ClipboardManager.OnPrimaryClipChangedListener { captureClip() }

    // Когда в последний раз переключили плавающий режим кнопкой в меню (uptime, мс).
    private var floatSwitchedAt = -MODE_SWITCH_GRACE_MS

    // Цвет меняют на экране настроек, пока клавиатура может быть открыта: применяем сразу.
    private val prefsListener = SharedPreferences.OnSharedPreferenceChangeListener { _, key ->
        if (key == "extra_row" && Native.setExtraRow(Prefs.extraRow(this))) {
            keyboard?.onLayoutModeChanged()
            keyboard?.invalidate()
        }
        if (key == "ai_style") {
            Native.setAiStyle(Prefs.aiStyle(this))
            keyboard?.invalidate()
        }
        if (key == "ai_model_active") {
            syncModel()
            keyboard?.invalidate()
        }
        if (key == Prefs.KEY_COLOR) {
            Native.setColor(Prefs.color(this))
            keyboard?.invalidate()
            navBarDark()
            navIcons()
        }
    }

    override fun onCreate() {
        super.onCreate()
        Prefs.listen(this, prefsListener)
        navBarDark()
        // Словари читаются в фоне: набор от них пока не зависит.
        val app = applicationContext
        Thread { Dictionaries.load(app) }.start()
        // Личные слова (то, что пользователь набирал по буквам) — из файлов в Rust.
        UserWords.load(app)
        // Буфер обмена: сохранённые записи с диска и слежение за системным буфером.
        clipboard.load()
        runCatching { clipManager?.addPrimaryClipChangedListener(clipListener) }
    }

    override fun onWindowHidden() {
        topToast.dismiss()
        panels.close()
        SyncManager.auto(applicationContext)
        super.onWindowHidden()
    }

    override fun onDestroy() {
        topToast.dismiss()
        panels.close()
        AiFixer.unload()
        runCatching { clipManager?.removePrimaryClipChangedListener(clipListener) }
        Prefs.unlisten(this, prefsListener)
        super.onDestroy()
    }

    override fun onCreateInputView(): View {
        val view = KeyboardView(this, this)
        // Язык, выбранный в прошлый раз (по умолчанию русский).
        Native.setLang(Prefs.lang(this))
        Native.setAutoSpace(Prefs.autoSpace(this))
        Native.setFloating(Prefs.floating(this))
        Native.setFloatPos(Prefs.floatX(this), Prefs.floatY(this))
        Native.setColor(Prefs.color(this))
        Native.setScale(Prefs.scale(this))
        Native.setExtraRow(Prefs.extraRow(this))
        Native.setAiStyle(Prefs.aiStyle(this))
        syncModel()
        keyboard = view
        Native.setClipCount(clipboard.size())
        Native.setTmplCount(templates.size())
        return view
    }

    override fun onStartInputView(info: EditorInfo?, restarting: Boolean) {
        super.onStartInputView(info, restarting)
        panels.close()
        SyncManager.auto(applicationContext)
        // Галочки могли переключить на экране настроек, пока клавиатура была скрыта.
        Native.setAutoSpace(Prefs.autoSpace(this))
        // Высоту ниже пересчитает onLayoutModeChanged.
        Native.setExtraRow(Prefs.extraRow(this))
        Native.setAiStyle(Prefs.aiStyle(this))
        // Модели могли добавить или удалить на экране «Нейросеть», пока клавиатура была скрыта.
        syncModel()
        // Режим и положение панели могли измениться, пока клавиатура была скрыта.
        val modeChanged = Native.setFloating(Prefs.floating(this))
        val posChanged = Native.setFloatPos(Prefs.floatX(this), Prefs.floatY(this))
        if (modeChanged || posChanged) keyboard?.onLayoutModeChanged()
        Native.setLearning(Prefs.learnWords(this) && canLearn(info))
        // Скопированное, пока слушатель не работал, тоже попадает в буфер клавиатуры.
        captureClip()
        Native.setClipCount(clipboard.size())
        // Шаблоны могли добавить или изменить в редакторе, пока клавиатура была скрыта.
        Native.setTmplCount(templates.size())
        // Без информации о поле Enter всегда вставляет перевод строки.
        val imeOptions = info?.imeOptions ?: EditorInfo.IME_FLAG_NO_ENTER_ACTION
        // Смена плавающего режима меняет окно клавиатуры, и приложение заново запускает ввод в том же
        // поле: открытое меню настроек при этом не закрываем, чтобы режим можно было откатить сразу.
        val afterModeSwitch = SystemClock.uptimeMillis() - floatSwitchedAt < MODE_SWITCH_GRACE_MS
        textFormat.packageName = info?.packageName.orEmpty()
        textFormat.telegramBased = TextFormat.isTelegramBased(packageManager, textFormat.packageName)
        if (restarting || afterModeSwitch) {
            Native.restart(imeOptions)
        } else {
            // Новое поле: оформление выключено (как и подсветка кнопок после reset).
            textFormat.mask = 0
            Native.reset(imeOptions)
        }
        Native.setFormat(textFormat.mask)
        // Размер мог измениться, а хвостик изменения размера после сброса убран: высота окна другая.
        Native.setScale(Prefs.scale(this))
        keyboard?.onLayoutModeChanged()
        keyboard?.refreshInset()
        keyboard?.invalidate()
        navBarDark()
        navIcons()
    }

    // Пароли, e-mail и адреса в личный словарь не попадают (как и поля, где ввод вовсе не запоминают:
    // для них Rust сам смотрит на флаг IME_FLAG_NO_PERSONALIZED_LEARNING).
    private fun canLearn(info: EditorInfo?): Boolean {
        val type = info?.inputType ?: return false
        if ((type and InputType.TYPE_MASK_CLASS) != InputType.TYPE_CLASS_TEXT) return false
        return when (type and InputType.TYPE_MASK_VARIATION) {
            InputType.TYPE_TEXT_VARIATION_PASSWORD,
            InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD,
            InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD,
            InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS,
            InputType.TYPE_TEXT_VARIATION_WEB_EMAIL_ADDRESS,
            InputType.TYPE_TEXT_VARIATION_URI -> false
            else -> true
        }
    }

    // Нижняя навигационная панель того же цвета, что и клавиатура (выбранный цвет или COLOR_BG).
    @Suppress("DEPRECATION")
    private fun navBarDark() {
        runCatching {
            val w = window?.window ?: return
            // В плавающем режиме клавиатура не занимает низ экрана: панель навигации прозрачная.
            val chosen = Prefs.color(this)
            // До Android 11 значки панели остаются светлыми: под ними светлый цвет не ставим.
            val keep = chosen == 0 || (Build.VERSION.SDK_INT < 30 && Native.isLight(chosen))
            val color = when {
                Prefs.floating(this) -> Color.TRANSPARENT
                keep -> NAV_BAR_COLOR
                else -> chosen
            }
            w.navigationBarColor = color
            if (Build.VERSION.SDK_INT >= 28) w.navigationBarDividerColor = color
            if (Build.VERSION.SDK_INT >= 29) w.isNavigationBarContrastEnforced = false
        }
    }

    // Значки навигационной панели: светлые на тёмной клавиатуре, тёмные на светлой.
    private fun navIcons() {
        if (Build.VERSION.SDK_INT >= 30) {
            val light = !Prefs.floating(this) && Native.isLight(Prefs.color(this))
            runCatching {
                window?.window?.insetsController?.setSystemBarsAppearance(
                    if (light) WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS else 0,
                    WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS,
                )
            }
        }
    }

    // Без полноэкранного режима в ландшафте.
    override fun onEvaluateFullscreenMode(): Boolean = false

    /**
     * Плавающий режим: окно клавиатуры выше панели, но приложение не сдвигается (клавиатура «ничего не
     * занимает»), а касаниям вне панели система даёт пройти в приложение — область касаний равна панели.
     * Границы панели считает Rust (Native.panelBound); без плавающего режима всё как обычно.
     */
    override fun onComputeInsets(outInsets: Insets) {
        super.onComputeInsets(outInsets)
        val view = keyboard ?: return
        val loc = IntArray(2)
        view.getLocationInWindow(loc)
        val left = Native.panelBound(0)
        if (left < 0) {
            // Обычный режим. Пока над клавиатурой стоит хвостик изменения размера, приложение не сдвигается
            // из-за него (хвостик лежит поверх), а касания мимо хвостика и клавиатуры проходят в приложение.
            val tailLeft = Native.tailBound(0)
            if (tailLeft < 0) return
            val bodyTop = loc[1] + Native.tailBound(3)
            outInsets.contentTopInsets = bodyTop
            outInsets.visibleTopInsets = bodyTop
            outInsets.touchableInsets = Insets.TOUCHABLE_INSETS_REGION
            outInsets.touchableRegion.set(loc[0], bodyTop, loc[0] + view.width, loc[1] + view.height)
            outInsets.touchableRegion.union(
                Rect(loc[0] + tailLeft, loc[1] + Native.tailBound(1), loc[0] + Native.tailBound(2), bodyTop),
            )
            return
        }
        val bottom = loc[1] + view.height
        outInsets.contentTopInsets = bottom
        outInsets.visibleTopInsets = bottom
        outInsets.touchableInsets = Insets.TOUCHABLE_INSETS_REGION
        outInsets.touchableRegion.set(
            loc[0] + left,
            loc[1] + Native.panelBound(1),
            loc[0] + Native.panelBound(2),
            loc[1] + Native.panelBound(3),
        )
    }

    // Вызывается из Rust.
    fun commit(text: String) {
        val connection = currentInputConnection ?: return
        textFormat.commit(connection, text)
    }

    /** Кнопка оформления (вызывается из Rust): бит 1 — Ж, 2 — К, 4 — Ч, 8 — З. */
    fun onFormat(bit: Int) {
        val connection = currentInputConnection ?: return
        textFormat.toggle(connection, bit)
        Native.setFormat(textFormat.mask)
        keyboard?.invalidate()
    }

    // Вызывается из Rust: ввод после свайп-слова. Пробел ставится, только если это слово
    // всё ещё перед курсором: после отправки сообщения или переноса курсора он не нужен.
    fun commitSpaced(after: String, text: String) {
        val connection = currentInputConnection ?: return
        // Знаки подчёркивания (U+0332) при сравнении не учитываются.
        val before = connection.getTextBeforeCursor(after.length * 2, 0)?.toString()?.replace("\u0332", "")
        val needSpace = before == null || before.endsWith(after)
        textFormat.commit(connection, if (needSpace) " $text" else text)
    }

    // Вызывается из Rust: свайп-слово после текста, набранного не свайпом. Пробел нужен, если
    // перед курсором буква, цифра или знак препинания.
    fun commitGlide(text: String) {
        val connection = currentInputConnection ?: return
        val last = connection.getTextBeforeCursor(2, 0)?.lastOrNull { it != '\u0332' }
        val needSpace = last != null && (last.isLetterOrDigit() || last in ".,!?;:…)")
        textFormat.commit(connection, if (needSpace) " $text" else text)
    }

    // Вызывается из Rust: Backspace сразу после свайпа. Слово убирается целиком вместе с пробелом,
    // который поставил commitSpaced. Если перед курсором уже не это слово или есть выделение —
    // обычный Backspace.
    fun deleteWord(word: String, after: String) {
        val connection = currentInputConnection ?: return
        val before = connection.getTextBeforeCursor(after.length + 1 + word.length, 0)?.toString()
        if (before == null || !before.endsWith(word) || !connection.getSelectedText(0).isNullOrEmpty()) {
            sendKey(KeyEvent.KEYCODE_DEL)
            return
        }
        val spaced = after.isNotEmpty() && before == "$after $word"
        connection.deleteSurroundingText(word.length + if (spaced) 1 else 0, 0)
    }

    fun sendKey(keyCode: Int) {
        sendDownUpKeyEvents(keyCode)
    }

    fun editorAction(action: Int) {
        currentInputConnection?.performEditorAction(action)
    }

    /** Язык переключили свайпом по пробелу: запоминаем выбор. */
    fun onLangChanged(code: Int) {
        Prefs.setLang(this, code)
    }

    /** Плавающий режим включили или выключили кнопкой в меню настроек: запоминаем выбор. */
    fun onFloatingChanged(enabled: Boolean) {
        floatSwitchedAt = SystemClock.uptimeMillis()
        Prefs.setFloating(this, enabled)
        navBarDark()
        // Высота окна клавиатуры и область касаний в новом режиме другие.
        keyboard?.onLayoutModeChanged()
    }

    /** Кнопка «Настройки клавиатуры» в меню: открываем экран настроек приложения (проверка обновлений, галочки). */
    fun openSettings() {
        val intent = Intent(this, SettingsActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        runCatching { startActivity(intent) }
    }

    /** Кнопка «📖» в меню клавиатуры: открываем экран со списком слов личного словаря. */
    fun openWords() {
        val intent = Intent(this, UserWordsActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        runCatching { startActivity(intent) }
    }

    /** Кнопка «Проверить обновления» в меню клавиатуры: ищем новую сборку на GitHub и ставим её. */
    fun checkForUpdate() {
        updater.check(manual = true)
    }

    /** Цвет выбран на палитре в меню клавиатуры (ARGB, 0 — стандартный): запоминаем выбор. */
    fun onColorChanged(color: Int) {
        Prefs.setColor(this, color)
    }

    /** Высоту клавиатуры изменили хвостиком (тысячные доли, 1000 — стандартная): запоминаем выбор. */
    fun onScaleChanged(permille: Int) {
        Prefs.setScale(this, permille)
    }

    /** Панель перетащили: запоминаем положение (тысячные доли свободного места). */
    fun onFloatMoved(x: Int, y: Int) {
        Prefs.setFloatPos(this, x, y)
    }

    /** Буфер обмена изменился: Rust узнаёт число записей, клавиатура перерисовывается. */
    private fun clipChanged() {
        Native.setClipCount(clipboard.size())
        keyboard?.invalidate()
        // Открытое меню буфера над клавиатурой показывает уже новый список.
        panels.refresh()
    }

    /**
     * Забрать то, что сейчас в системном буфере, в буфер клавиатуры: текст — сразу, картинку — копией
     * в приватную папку (адрес из системного буфера живёт недолго). Помеченное приложением как
     * конфиденциальное (пароли менеджеров паролей) не берётся.
     */
    private fun captureClip() {
        val manager = clipManager ?: return
        val clip = runCatching { manager.primaryClip }.getOrNull() ?: return
        if (clip.itemCount == 0) return
        val description = clip.description
        if (description.extras?.getBoolean(EXTRA_IS_SENSITIVE, false) == true) return
        val item = clip.getItemAt(0)
        val uri = item.uri
        if (uri != null && description.hasMimeType("image/*")) {
            // Свой же адрес (картинку вернули в системный буфер при вставке) заново не копируем.
            if (uri.authority == ClipboardProvider.AUTHORITY) return
            val key = uri.toString()
            if (key == lastImageUri) return
            lastImageUri = key
            val mime = (0 until description.mimeTypeCount)
                .map { description.getMimeType(it) }
                .firstOrNull { it.startsWith("image/") } ?: "image/png"
            val resolver = contentResolver
            // Чтение файла — не в главном потоке.
            Thread {
                val added = runCatching {
                    val bytes = resolver.openInputStream(uri)?.use { ClipboardStore.readLimited(it) }
                    bytes != null && clipboard.addImage(bytes, mime)
                }.getOrDefault(false)
                if (added) mainHandler.post { clipChanged() }
            }.start()
            return
        }
        val text = item.text?.toString() ?: return
        lastImageUri = null
        if (clipboard.addText(text)) clipChanged()
    }

    /** Карточку буфера обмена нажали (Rust уже закрыл панель): вставляем запись №n (0 — самая новая). */
    fun onClipPaste(n: Int) {
        val entry = clipboard.get(n) ?: return
        val text = entry.text
        if (text != null) currentInputConnection?.commitText(text, 1) else pasteImage(entry)
    }

    /** Долгое нажатие на карточку: убираем запись №n. */
    fun onClipDelete(n: Int) {
        clipboard.remove(n)
        clipChanged()
    }

    /** Кнопка очистки в панели буфера обмена: убираем все записи. */
    fun onClipClear() {
        clipboard.clear()
        clipChanged()
    }

    /** Карточку шаблона нажали (Rust уже закрыл панель): вставляем шаблон №n. */
    fun onTemplatePaste(n: Int) {
        val text = templates.get(n) ?: return
        currentInputConnection?.commitText(text, 1)
    }

    /** Долгое нажатие на карточку шаблона №n: поле правки раскрывается прямо в меню. */
    fun onTemplateEdit(n: Int) {
        panels.startTemplateEdit(n)
    }

    /** «Новый шаблон»: на месте кнопки в меню появляется поле ввода. */
    fun onTemplateAdd() {
        panels.startTemplateEdit(-1)
    }

    /**
     * Вставить картинку в поле ввода. Поле, которое принимает картинки, получает её сразу; для остальных
     * картинка кладётся в системный буфер обмена, чтобы вставить её вручную.
     */
    private fun pasteImage(entry: ClipEntry) {
        val name = entry.file ?: return
        if (!clipboard.fileOf(entry).isFile) {
            showToast("Файл картинки не найден.", long = false)
            return
        }
        val uri = ClipboardProvider.uriFor(name)
        val mime = entry.mime ?: "image/png"
        val connection = currentInputConnection
        if (Build.VERSION.SDK_INT >= 25 && connection != null) {
            val sent = runCatching {
                val info = InputContentInfo(uri, ClipDescription("image", arrayOf(mime)))
                connection.commitContent(info, InputConnection.INPUT_CONTENT_GRANT_READ_URI_PERMISSION, null)
            }.getOrDefault(false)
            if (sent) return
        }
        runCatching {
            clipManager?.setPrimaryClip(ClipData.newUri(contentResolver, "image", uri))
            showToast("Это поле не принимает картинки. Она лежит в буфере — вставьте через меню поля.")
        }
    }

    // Растёт при каждой смене поля: ответ нейросети не должен попасть в чужое поле.
    private var inputSession = 0

    override fun onStartInput(attribute: EditorInfo?, restarting: Boolean) {
        super.onStartInput(attribute, restarting)
        if (!restarting) inputSession++
    }

    override fun onFinishInput() {
        panels.close()
        inputSession++
        super.onFinishInput()
    }

    /** Кнопка «AI» в меню и в дополнительном ряду: экран нейросети. */
    fun openAi() {
        val intent = Intent(this, AiModelActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        runCatching { startActivity(intent) }
    }

    /** Кнопка «✓» (вызывается из Rust): исправить выделение или последнее предложение. */
    fun onAiFix() {
        if (!aiReady()) return
        val connection = currentInputConnection ?: return
        val selected = connection.getSelectedText(0)?.toString().orEmpty()
        val fromSelection = selected.isNotEmpty()
        val original = if (fromSelection) selected else lastSentence(connection) ?: return
        val core = original.trim()
        if (core.isEmpty()) {
            showToast("Нечего исправлять.", long = false)
            return
        }
        if (core.length > AI_MAX_CHARS) {
            showToast("Слишком длинный текст: выделите не больше $AI_MAX_CHARS символов.")
            return
        }
        val session = inputSession
        showToast(if (AiFixer.loaded) "Исправляю…" else "Загружаю модель…")
        AiFixer.fix(applicationContext, core) { result ->
            val fixed = result.getOrElse {
                showToast("Нейросеть не сработала: ${it.message ?: it.javaClass.simpleName}")
                return@fix
            }
            if (fixed == core) {
                showToast("Менять нечего.", long = false)
                return@fix
            }
            val lead = original.takeWhile { it.isWhitespace() }
            val trail = original.takeLastWhile { it.isWhitespace() }
            replaceText(session, original, lead + fixed + trail, fromSelection)
        }
    }

    /** Кнопка «→» (вызывается из Rust): дописать текст перед курсором. */
    fun onAiContinue() {
        if (!aiReady()) return
        val connection = currentInputConnection ?: return
        if (!connection.getSelectedText(0).isNullOrEmpty()) {
            showToast("Снимите выделение: продолжение добавляется у курсора.", long = false)
            return
        }
        val before = connection.getTextBeforeCursor(AI_CONTEXT_CHARS, 0)?.toString().orEmpty()
        // Если взят не весь текст, начинаем с целого предложения или хотя бы слова.
        val context = if (before.length < AI_CONTEXT_CHARS) before else {
            val cut = SENTENCE_END.find(before)?.range?.last ?: before.indexOf(' ')
            before.substring(cut + 1)
        }
        if (context.isBlank()) {
            showToast("Сначала напишите начало текста.", long = false)
            return
        }
        val session = inputSession
        showToast(if (AiFixer.loaded) "Дописываю…" else "Загружаю модель…")
        AiFixer.continueText(applicationContext, context) { result ->
            val added = result.getOrElse {
                showToast("Нейросеть не сработала: ${it.message ?: it.javaClass.simpleName}")
                return@continueText
            }
            val target = currentInputConnection
            if (session != inputSession || target == null || !target.getSelectedText(0).isNullOrEmpty() ||
                target.getTextBeforeCursor(context.length, 0)?.toString() != context
            ) {
                showToast("Текст изменился — продолжение не вставлено.")
                return@continueText
            }
            target.commitText(added, 1)
            topToast.dismiss()
        }
    }

    /** Подпись крайней кнопки ряда: какая по счёту модель выбрана и сколько их загружено. */
    private fun syncModel() {
        val models = ModelStore.list(this)
        val active = ModelStore.active(this)
        Native.setModel(models.indexOfFirst { it.name == active }.coerceAtLeast(0), models.size)
    }

    /** Крайняя кнопка ряда (вызывается из Rust): следующая загруженная модель по кругу. */
    fun onModelNext() {
        val models = ModelStore.list(this)
        if (models.isEmpty()) {
            Native.setModel(0, 0)
            keyboard?.invalidate()
            showToast("Моделей нет: добавьте её на экране «Нейросеть».")
            return
        }
        if (AiFixer.busy) {
            showToast("Нейросеть занята: модель можно сменить, когда она закончит.", long = false)
            return
        }
        val current = models.indexOfFirst { it.name == ModelStore.active(this) }.coerceAtLeast(0)
        val next = (current + 1) % models.size
        ModelStore.setActive(this, models[next].name)
        Native.setModel(next, models.size)
        keyboard?.invalidate()
        val note = if (models.size == 1) " (она одна)" else ""
        showToast("Модель: ${models[next].name}$note", long = false)
    }

    /** Кнопка стиля (вызывается из Rust): запоминаем выбор и называем стиль целиком. */
    fun onAiStyle(code: Int) {
        Prefs.setAiStyle(this, code)
        val title = AiStyles.styles.getOrNull(code)?.title ?: return
        showToast("Стиль: $title", long = false)
    }

    /** Кнопка «↻» (вызывается из Rust): переписать выделение или весь текст поля в текущем стиле. */
    fun onAiRewrite() {
        val style = Prefs.aiStyle(this)
        if (style == 0) {
            showToast("Сначала выберите стиль: кнопка «Стиль» в верхнем ряду над «х».", long = false)
            return
        }
        if (!aiReady()) return
        val connection = currentInputConnection ?: return
        val selected = connection.getSelectedText(0)?.toString().orEmpty()
        val fromSelection = selected.isNotEmpty()
        val original = if (fromSelection) selected else readField(connection, AI_REWRITE_CHARS).text
        val core = original.trim()
        if (core.isEmpty()) {
            showToast("Нечего переписывать.", long = false)
            return
        }
        if (original.length > AI_REWRITE_CHARS) {
            showToast("Слишком длинный текст: выделите не больше $AI_REWRITE_CHARS символов.")
            return
        }
        val session = inputSession
        showToast(if (AiFixer.loaded) "Переписываю…" else "Загружаю модель…")
        AiFixer.rewrite(applicationContext, core, style) { result ->
            val rewritten = result.getOrElse {
                showToast("Нейросеть не сработала: ${it.message ?: it.javaClass.simpleName}")
                return@rewrite
            }
            if (rewritten == core) {
                showToast("Менять нечего.", long = false)
                return@rewrite
            }
            val value = original.takeWhile { it.isWhitespace() } + rewritten + original.takeLastWhile { it.isWhitespace() }
            if (fromSelection) replaceText(session, original, value, true, "Переписано")
            else replaceAll(session, original, value)
        }
    }

    /** Кнопка «✍» (вызывается из Rust): весь текст поля — нейросети, ответ дописывается в конец. */
    fun onAiTask() {
        if (!aiReady()) return
        val connection = currentInputConnection ?: return
        val original = readField(connection, AI_TASK_CHARS).text
        if (original.isBlank()) {
            showToast("Сначала напишите задачу.", long = false)
            return
        }
        if (original.length > AI_TASK_CHARS) {
            showToast("Слишком длинный текст: не больше $AI_TASK_CHARS символов.")
            return
        }
        val session = inputSession
        showToast(if (AiFixer.loaded) "Дописываю задачу…" else "Загружаю модель…")
        AiFixer.extendTask(applicationContext, original) { result ->
            val added = result.getOrElse {
                showToast("Нейросеть не сработала: ${it.message ?: it.javaClass.simpleName}")
                return@extendTask
            }
            val target = moveToEnd(session, original)
            if (target == null) {
                showToast("Текст изменился — дополнение не вставлено.")
                return@extendTask
            }
            target.commitText(added, 1)
            topToast.dismiss()
        }
    }

    /** Кнопка «🙂» (вызывается из Rust): расставить смайлики в выделении или во всём тексте поля. */
    fun onAiEmoji() {
        if (!aiReady()) return
        val connection = currentInputConnection ?: return
        val selected = connection.getSelectedText(0)?.toString().orEmpty()
        val fromSelection = selected.isNotEmpty()
        val original = if (fromSelection) selected else readField(connection, AI_REWRITE_CHARS).text
        if (original.isBlank()) {
            showToast("Сначала напишите текст.", long = false)
            return
        }
        if (original.length > AI_REWRITE_CHARS) {
            showToast("Слишком длинный текст: выделите не больше $AI_REWRITE_CHARS символов.")
            return
        }
        val session = inputSession
        showToast(if (AiFixer.loaded) "Подбираю смайлики…" else "Загружаю модель…")
        AiFixer.addEmoji(applicationContext, original, Prefs.aiStyle(this)) { result ->
            val value = result.getOrElse {
                showToast("Нейросеть не сработала: ${it.message ?: it.javaClass.simpleName}")
                return@addEmoji
            }
            if (value == original) {
                showToast("Смайлики добавлять некуда.", long = false)
                return@addEmoji
            }
            if (fromSelection) replaceText(session, original, value, true, "Смайлики расставлены")
            else replaceAll(session, original, value, "Смайлики расставлены")
        }
    }

    // Весь текст поля: до курсора, выделение и после курсора. [end] — позиция конца текста в поле.
    private class Field(val text: String, val end: Int)

    // Читается не больше limit + 1 символа с каждой стороны: длиннее [limit] — значит, текст не влез.
    private fun readField(connection: InputConnection, limit: Int): Field {
        val before = connection.getTextBeforeCursor(limit + 1, 0)?.toString().orEmpty()
        val selected = connection.getSelectedText(0)?.toString().orEmpty()
        val after = connection.getTextAfterCursor(limit + 1, 0)?.toString().orEmpty()
        val extracted = connection.getExtractedText(ExtractedTextRequest(), 0)
        val cursor = if (extracted == null) before.length + selected.length
        else extracted.startOffset + maxOf(extracted.selectionStart, extracted.selectionEnd)
        return Field(before + selected + after, cursor + after.length)
    }

    // Ставит курсор в конец поля, если поле и весь текст остались теми же; иначе null.
    private fun moveToEnd(session: Int, original: String): InputConnection? {
        val connection = currentInputConnection ?: return null
        if (session != inputSession) return null
        val field = readField(connection, original.length)
        if (field.text != original) return null
        connection.setSelection(field.end, field.end)
        // Поле могло не переставить курсор: тогда ничего не вставляем и не удаляем.
        if (!connection.getSelectedText(0).isNullOrEmpty() || !connection.getTextAfterCursor(1, 0).isNullOrEmpty()) return null
        if (connection.getTextBeforeCursor(original.length, 0)?.toString() != original) return null
        return connection
    }

    // Замена всего текста поля; прежний вариант — в буфер клавиатуры.
    private fun replaceAll(session: Int, original: String, value: String, verb: String = "Переписано") {
        val connection = moveToEnd(session, original)
        if (connection == null) {
            showToast("Текст изменился — замена не вставлена.")
            return
        }
        if (clipboard.addText(original)) clipChanged()
        connection.beginBatchEdit()
        connection.deleteSurroundingText(original.length, 0)
        connection.commitText(value, 1)
        connection.endBatchEdit()
        showToast("$verb. Прежний текст — в буфере 📋.", long = false)
    }

    // Общие проверки перед обращением к нейросети.
    private fun aiReady(): Boolean {
        if (isPasswordField(currentInputEditorInfo)) {
            showToast("В полях пароля нейросеть не работает.", long = false)
            return false
        }
        if (AiFixer.busy) {
            showToast("Нейросеть ещё занята предыдущим запросом…", long = false)
            return false
        }
        if (!ModelStore.file(this).isFile) {
            showToast("Модель не подключена. Выберите файл .litertlm.")
            openAi()
            return false
        }
        return true
    }

    // Заменяем, только если поле и текст остались теми же, что были отданы нейросети.
    private fun replaceText(
        session: Int,
        original: String,
        fixed: String,
        fromSelection: Boolean,
        verb: String = "Исправлено",
    ) {
        val connection = currentInputConnection
        val current = if (fromSelection) connection?.getSelectedText(0)
        else connection?.getTextBeforeCursor(original.length, 0)
        if (session != inputSession || connection == null || current?.toString() != original ||
            (!fromSelection && !connection.getSelectedText(0).isNullOrEmpty())
        ) {
            showToast("Текст изменился — замена не вставлена.")
            return
        }
        // Прежний вариант — в буфер клавиатуры, чтобы его можно было вернуть.
        if (clipboard.addText(original)) clipChanged()
        connection.beginBatchEdit()
        if (!fromSelection) connection.deleteSurroundingText(original.length, 0)
        connection.commitText(fixed, 1)
        connection.endBatchEdit()
        showToast("$verb. Прежний текст — в буфере 📋.", long = false)
    }

    // Последнее предложение текущей строки перед курсором; null — взять его целиком нельзя.
    private fun lastSentence(connection: InputConnection): String? {
        val before = connection.getTextBeforeCursor(AI_MAX_CHARS + 1, 0)?.toString().orEmpty()
        val line = before.substringAfterLast('\n')
        val end = line.trimEnd().length
        val start = SENTENCE_END.findAll(line).map { it.range.last + 1 }.lastOrNull { it < end } ?: 0
        if (start == 0 && line.length > AI_MAX_CHARS) {
            showToast("Слишком длинное предложение: выделите часть текста.")
            return null
        }
        return line.substring(start)
    }

    private fun isPasswordField(info: EditorInfo?): Boolean {
        val type = info?.inputType ?: return false
        val variation = type and InputType.TYPE_MASK_VARIATION
        return when (type and InputType.TYPE_MASK_CLASS) {
            InputType.TYPE_CLASS_TEXT -> variation == InputType.TYPE_TEXT_VARIATION_PASSWORD ||
                variation == InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD ||
                variation == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD
            InputType.TYPE_CLASS_NUMBER -> variation == InputType.TYPE_NUMBER_VARIATION_PASSWORD
            else -> false
        }
    }

    /**
     * Вызывается из Rust перед запоминанием: целое слово перед курсором. Пусто, если поле его не
     * отдаёт или курсор стоит внутри слова.
     */
    fun wordBeforeCursor(): String {
        val connection = currentInputConnection ?: return ""
        if (connection.getTextAfterCursor(1, 0)?.firstOrNull()?.isLetter() == true) return ""
        val before = connection.getTextBeforeCursor(WORD_LOOKBACK, 0) ?: return ""
        return before.toString().takeLastWhile { it.isLetter() }
    }

    /** Запомнено новое слово: сохраняем личный словарь в файлы (вызывается из Rust). */
    fun onUserWordsChanged() {
        UserWords.save(applicationContext)
    }

    private companion object {
        /** Столько после переключения режима повторный старт ввода считается его следствием (мс). */
        const val MODE_SWITCH_GRACE_MS = 2000L

        /** Сколько символов перед курсором читать, чтобы взять слово целиком (больше самого длинного). */
        const val WORD_LOOKBACK = 64

        /** Самый длинный текст для нейросети (символов): у маленьких моделей короткий контекст. */
        const val AI_MAX_CHARS = 1000

        /** Сколько текста перед курсором видит нейросеть, когда дописывает. */
        const val AI_CONTEXT_CHARS = 600

        /** Самый длинный текст для переписывания в стиле (символов). */
        const val AI_REWRITE_CHARS = 2000

        /** Самый длинный текст задачи, который дописывает нейросеть (символов). */
        const val AI_TASK_CHARS = 4000

        /** Конец предыдущего предложения. */
        val SENTENCE_END = Regex("[.!?…]+[\"»)]*\\s+")
        val NAV_BAR_COLOR: Int = Color.parseColor("#202124")

        /** Приложение пометило скопированное как конфиденциальное (ClipDescription.EXTRA_IS_SENSITIVE, Android 13+). */
        const val EXTRA_IS_SENSITIVE = "android.content.extra.IS_SENSITIVE"
    }
}
