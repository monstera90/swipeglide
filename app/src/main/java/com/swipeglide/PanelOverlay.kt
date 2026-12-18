package com.swipeglide
// Версия: 1.2 (18.12)

import android.content.ClipboardManager
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.graphics.Outline
import android.graphics.Rect
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.StateListDrawable
import android.os.Build
import android.text.Selection
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.style.ForegroundColorSpan
import android.util.LruCache
import android.util.TypedValue
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewOutlineProvider
import android.view.WindowInsets
import android.view.WindowManager
import android.view.inputmethod.InputConnection
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.PopupWindow
import android.widget.ScrollView
import android.widget.TextView
import kotlin.math.min

/**
 * Меню шаблонов и буфера обмена над клавиатурой: правая половина экрана, от верхнего края
 * свободного места до самой клавиатуры. Каждая запись — отдельная скруглённая карточка, между
 * карточками прозрачные промежутки (видно содержимое приложения). Текст — две строки, картинка —
 * крупная миниатюра.
 *
 * Это PopupWindow, прикреплённое к окну клавиатуры: фокус оно не берёт, касания мимо карточек
 * проходят в приложение. Открывает меню [KeyboardView] сразу после нажатия 📋 / 📝 (Rust при этом
 * возвращает клавиатуру к буквам — Native.closePanels), закрывает — любое касание клавиатуры,
 * выбор карточки, скрытие клавиатуры или смена поля.
 *
 * Нажатие по карточке — вставить; удержание — удалить запись буфера / править шаблон. Шаблон правится
 * прямо здесь: «Новый шаблон» превращается в поле ввода, удержание карточки шаблона раскрывает её в такое
 * же поле с крестиком «удалить». Пока поле открыто, набранное клавиатурой уходит в него ([inputConnection]),
 * а не в приложение; длина — не больше [TemplateStore.MAX_TEXT]. Касание мимо (не по клавиатуре и не по
 * меню) сворачивает поле в обычную карточку и сохраняет шаблон.
 *
 * Повторное нажатие на 📋 / 📝, пока меню этого вида открыто, прячет его (см. [KeyboardView]).
 */
class PanelOverlay(private val service: SwipeGlideService) {

    enum class Kind { CLIPBOARD, TEMPLATES }

    private val ctx: Context = service
    private val density = ctx.resources.displayMetrics.density
    private var popup: PopupWindow? = null
    private var anchor: View? = null
    private var kind: Kind? = null
    private val thumbs = LruCache<String, Bitmap>(THUMB_CACHE)
    private val spaces = Regex("\\s+")

    val isShowing: Boolean get() = popup != null

    /** Какое меню открыто сейчас (`null` — никакое). */
    val shownKind: Kind? get() = if (popup != null) kind else null

    // Правка шаблона в самом меню: номер шаблона (−1 — новый), исходный текст, сам текст и его ввод.
    private var editIndex: Int? = null
    private var editInitial = ""
    private var editable = SpannableStringBuilder()
    private var editConn: TemplateInput? = null
    private var editText: TextView? = null
    private var editCounter: TextView? = null
    private var editCard: View? = null
    private var colors: Colors? = null

    // Где стоит окно: нужно, чтобы менять его высоту, пока растёт текст в поле.
    private var scroll: ScrollView? = null
    private var contentView: LinearLayout? = null
    private var popupX = 0
    private var popupWidth = 0
    private var popupBottomY = 0
    private var popupMaxHeight = 0
    private var corrX = 0
    private var corrY = 0

    /** Пока шаблон правится, клавиатура пишет сюда, а не в приложение. */
    val inputConnection: InputConnection? get() = if (editIndex != null) editConn else null

    /** Показать меню [kind] над клавиатурой [anchor] (вид клавиатуры на экране). Прежнее меню заменяется. */
    fun show(anchor: View, kind: Kind) {
        close()
        build(anchor, kind)
    }

    private fun build(anchor: View, kind: Kind) {
        if (!anchor.isAttachedToWindow || anchor.windowToken == null) return
        this.anchor = anchor
        this.kind = kind

        val colors = Colors.current(ctx)
        this.colors = colors
        val content = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            val p = halfGap()
            setPadding(0, p, 0, p)
        }
        editText = null
        editCounter = null
        editCard = null
        when (kind) {
            Kind.CLIPBOARD -> fillClipboard(content, colors)
            Kind.TEMPLATES -> fillTemplates(content, colors)
        }

        val width = menuWidth()
        val bottomEdge = bottomEdge(anchor)
        val topEdge = topInset() + dp(8)
        val maxHeight = (bottomEdge - topEdge).coerceAtLeast(dp(80))

        val scrollView = ScrollView(ctx).apply {
            isVerticalScrollBarEnabled = false
            overScrollMode = View.OVER_SCROLL_NEVER
            clipToPadding = false
            addView(content, ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
            // Пока окно не поставили на место, его не видно.
            alpha = 0f
        }
        content.measure(
            View.MeasureSpec.makeMeasureSpec(width, View.MeasureSpec.EXACTLY),
            View.MeasureSpec.makeMeasureSpec(0, View.MeasureSpec.UNSPECIFIED),
        )
        val height = min(content.measuredHeight, maxHeight)

        val editing = editIndex != null
        val window = PopupWindow(scrollView, width, height).apply {
            isFocusable = false
            isTouchable = true
            // Пока поле открыто, окно узнаёт о касаниях мимо себя (ACTION_OUTSIDE); сами касания идут дальше.
            isOutsideTouchable = editing
            isClippingEnabled = false
            if (Build.VERSION.SDK_INT >= 29) isTouchModal = false
            if (editing) {
                setTouchInterceptor { _, ev ->
                    if (ev.actionMasked == MotionEvent.ACTION_OUTSIDE) {
                        onOutsideTouch(ev)
                        true
                    } else {
                        false
                    }
                }
            }
        }
        val x = anchorScreenWidth() - width - dp(SIDE_DP)
        val y = bottomEdge - height - dp(BOTTOM_DP)
        try {
            window.showAtLocation(anchor, Gravity.TOP or Gravity.START, x, y)
        } catch (e: RuntimeException) {
            return
        }
        popup = window
        scroll = scrollView
        contentView = content
        popupX = x
        popupWidth = width
        popupBottomY = bottomEdge - dp(BOTTOM_DP)
        popupMaxHeight = maxHeight
        corrX = 0
        corrY = 0
        // Откуда считается отступ у окна, прикреплённого к окну клавиатуры, зависит от версии системы:
        // после первой раскладки смотрим, где окно оказалось на самом деле, и сдвигаем.
        scrollView.post {
            if (popup !== window) return@post
            val at = IntArray(2)
            scrollView.getLocationOnScreen(at)
            val dx = x - at[0]
            val dy = y - at[1]
            if (dx != 0 || dy != 0) {
                corrX = dx
                corrY = dy
                runCatching { window.update(x + dx, y + dy, width, height) }
                scrollView.postDelayed({ scrollView.alpha = 1f }, SETTLE_MS)
            } else {
                scrollView.alpha = 1f
            }
            // Раскрытое поле всегда на виду.
            editCard?.let { card -> scrollView.scrollTo(0, (card.top - dp(4)).coerceAtLeast(0)) }
            // Буфер длиннее экрана: сразу виден его низ — самые новые записи.
            if (kind == Kind.CLIPBOARD) scrollView.scrollTo(0, content.height)
        }
    }

    /** Содержимое изменилось (буфер, шаблоны): перестроить открытое меню. Открытое поле правки остаётся. */
    fun refresh() {
        val view = anchor ?: return
        val shown = kind ?: return
        if (popup == null) return
        dismissPopup()
        build(view, shown)
    }

    /** Закрыть меню. Если шаблон правился — он сохраняется. */
    fun close() {
        if (editIndex != null) commitEdit(rebuild = false)
        dismissPopup()
        anchor = null
        kind = null
    }

    private fun dismissPopup() {
        popup?.let { runCatching { it.dismiss() } }
        popup = null
        scroll = null
        contentView = null
    }

    /** Касание клавиатуры: меню закрывается, но не пока в нём правится шаблон (иначе нечем было бы набирать). */
    fun onKeyboardTouch() {
        if (editIndex == null) close()
    }

    // ---------------------------------------------------------------- наполнение

    private fun fillClipboard(root: LinearLayout, colors: Colors) {
        val entries = service.clipboard.snapshot()
        root.addView(actionCard(colors, "🗑  Очистить буфер", enabled = entries.isNotEmpty()) {
            // Буфер изменился — сервис сам перестроит открытое меню (clipChanged).
            service.onClipClear()
        })
        if (entries.isEmpty()) {
            root.addView(hintCard(colors, "Здесь будут последние ${ClipboardStore.MAX} скопированных текстов и картинок."))
            return
        }
        // Сверху самая старая запись, внизу самая новая (у большого пальца): идём с конца списка.
        // Номер записи для вставки и удаления остаётся прежним (0 — самая новая).
        for (i in entries.indices.reversed()) {
            val entry = entries[i]
            val card = if (entry.isImage) imageCard(colors, entry) else textCard(colors, entry.text.orEmpty())
            card.setOnClickListener {
                close()
                service.onClipPaste(i)
            }
            card.setOnLongClickListener {
                it.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
                service.onClipDelete(i)
                true
            }
            root.addView(card)
        }
    }

    private fun fillTemplates(root: LinearLayout, colors: Colors) {
        val texts = service.templates.snapshot()
        if (editIndex == -1) {
            // «Новый шаблон» уже нажат: на его месте поле ввода.
            root.addView(editField(colors, "Новый шаблон…"))
        } else {
            root.addView(actionCard(colors, "＋  Новый шаблон", enabled = true) {
                startTemplateEdit(-1)
            })
        }
        if (texts.isEmpty()) {
            if (editIndex != -1) {
                root.addView(
                    hintCard(
                        colors,
                        "Здесь будут ваши шаблоны сообщений (до ${TemplateStore.MAX}). Нажать — вставить, удержать — изменить.",
                    ),
                )
            }
            return
        }
        for (i in texts.indices) {
            if (editIndex == i) {
                root.addView(editField(colors, ""))
                continue
            }
            val card = textCard(colors, texts[i])
            card.setOnClickListener {
                if (editIndex != null) {
                    // Нажали другую карточку, пока поле открыто: это «мимо» — поле сворачивается, вставки нет.
                    commitEdit(rebuild = true)
                    return@setOnClickListener
                }
                close()
                service.onTemplatePaste(i)
            }
            card.setOnLongClickListener {
                it.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
                startTemplateEdit(i)
                true
            }
            root.addView(card)
        }
    }

    // ---------------------------------------------------------------- правка шаблона

    /**
     * Раскрыть поле правки: [index] — номер шаблона, −1 — новый. Прежнее открытое поле сохраняется.
     * Вызывается и из сервиса (Rust), если событие пришло оттуда.
     */
    fun startTemplateEdit(index: Int) {
        val view = anchor ?: return
        if (kind != Kind.TEMPLATES || popup == null) return
        if (editIndex != null) commitEdit(rebuild = false)
        val store = service.templates
        val initial: String
        if (index < 0) {
            if (store.size() >= TemplateStore.MAX) {
                service.showToast("Уже ${TemplateStore.MAX} шаблонов. Удалите ненужный: удержите его карточку.")
                refresh()
                return
            }
            initial = ""
        } else {
            val current = store.get(index) ?: run {
                refresh()
                return
            }
            if (current.length > TemplateStore.MAX_TEXT) {
                service.showToast("Шаблон длиннее ${TemplateStore.MAX_TEXT} символов: если изменить его, он сократится.", long = false)
            }
            initial = current.take(TemplateStore.MAX_TEXT)
        }
        editInitial = initial
        editable = SpannableStringBuilder(initial)
        Selection.setSelection(editable, editable.length)
        editConn = TemplateInput(
            view,
            editable,
            TemplateStore.MAX_TEXT,
            onChange = { onEditChanged() },
            onLimit = { service.showToast("Не больше ${TemplateStore.MAX_TEXT} символов.", long = false) },
            onDone = { view.post { commitEdit(rebuild = true) } },
        )
        editIndex = index
        refresh()
    }

    /** Поле потеряло фокус (или закрывается меню): сохранить изменённый шаблон и свернуть поле. */
    private fun commitEdit(rebuild: Boolean) {
        val index = editIndex ?: return
        val raw = editable.toString()
        val text = raw.trim()
        editIndex = null
        editConn = null
        // Не тронутый шаблон не перезаписываем (старый длиннее лимита остаётся как был).
        if (raw != editInitial && text.isNotEmpty()) {
            val store = service.templates
            val saved = if (index < 0) store.add(text) else store.update(index, text)
            if (saved) service.templatesChanged() else service.showToast("Не удалось сохранить шаблон.", long = false)
        }
        if (rebuild) refresh()
    }

    /** Крестик в поле: у существующего шаблона — удалить, у нового — отменить. */
    private fun onCross() {
        val index = editIndex ?: return
        editIndex = null
        editConn = null
        if (index >= 0) {
            service.templates.remove(index)
            service.templatesChanged()
        }
        refresh()
    }

    /** Касание мимо меню: если оно не по клавиатуре, поле сворачивается. */
    private fun onOutsideTouch(ev: MotionEvent) {
        val view = anchor ?: return
        if (editIndex == null) return
        if (keyboardRect(view).contains(ev.rawX.toInt(), ev.rawY.toInt())) return
        view.post { commitEdit(rebuild = true) }
    }

    /** Где клавиатура на экране (в плавающем режиме — её панель). Касания внутри — набор текста, не «мимо». */
    private fun keyboardRect(anchor: View): Rect {
        val at = IntArray(2)
        anchor.getLocationOnScreen(at)
        val top = Native.panelBound(1)
        val left = Native.panelBound(0)
        return if (top >= 0 && left >= 0) {
            Rect(at[0] + left, at[1] + top, at[0] + Native.panelBound(2), at[1] + Native.panelBound(3))
        } else {
            Rect(at[0], at[1], at[0] + anchor.width, at[1] + anchor.height)
        }
    }

    /** Удержание на раскрытом поле — вставка текста из буфера обмена (по месту курсора). */
    private fun pasteIntoEdit() {
        val connection = editConn ?: return
        val system = runCatching {
            val clip = ctx.getSystemService(ClipboardManager::class.java).primaryClip
            if (clip != null && clip.itemCount > 0) clip.getItemAt(0).text?.toString() else null
        }.getOrNull()
        val text = system?.takeIf { it.isNotBlank() }
            ?: service.clipboard.snapshot().firstOrNull { !it.isImage && !it.text.isNullOrBlank() }?.text
        if (text.isNullOrBlank()) {
            service.showToast("В буфере обмена нет текста.", long = false)
            return
        }
        connection.commitText(text.trim(), 1)
    }

    /** Текст изменился: обновить поле на месте (без перестройки меню) и подогнать высоту окна. */
    private fun onEditChanged() {
        val field = editText ?: return
        val colors = colors ?: return
        field.text = renderEdit(colors)
        editCounter?.text = "${editable.length}/${TemplateStore.MAX_TEXT}"
        relayout()
    }

    private fun relayout() {
        val window = popup ?: return
        val content = contentView ?: return
        content.measure(
            View.MeasureSpec.makeMeasureSpec(popupWidth, View.MeasureSpec.EXACTLY),
            View.MeasureSpec.makeMeasureSpec(0, View.MeasureSpec.UNSPECIFIED),
        )
        val height = min(content.measuredHeight, popupMaxHeight)
        runCatching { window.update(popupX + corrX, popupBottomY - height + corrY, popupWidth, height) }
    }

    /** Текст поля с курсором на месте ввода; пустое поле — подсказка. */
    private fun renderEdit(colors: Colors): CharSequence {
        val text = editable.toString()
        val at = Selection.getSelectionEnd(editable).coerceIn(0, text.length)
        val out = SpannableStringBuilder()
        if (text.isEmpty()) {
            out.append(CURSOR)
            val from = out.length
            out.append(editHint)
            out.setSpan(ForegroundColorSpan(colors.hint), from, out.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        } else {
            out.append(text, 0, at).append(CURSOR).append(text, at, text.length)
        }
        return out
    }

    private var editHint = ""

    /** Раскрытое поле: весь текст, счётчик символов и крестик. */
    private fun editField(colors: Colors, hint: String): View {
        editHint = hint
        val text = TextView(ctx).apply {
            setTextColor(colors.ink)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f)
            gravity = Gravity.TOP
            this.text = renderEdit(colors)
            // Нажатие не делает ничего (фокус остаётся), удержание — вставка.
            setOnClickListener { }
            setOnLongClickListener {
                it.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
                pasteIntoEdit()
                true
            }
        }
        val counter = TextView(ctx).apply {
            setTextColor(colors.hint)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f)
            gravity = Gravity.END
            this.text = "${editable.length}/${TemplateStore.MAX_TEXT}"
        }
        val column = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            addView(text, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
            addView(
                counter,
                LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
                    .apply { topMargin = dp(2) },
            )
        }
        val cross = TextView(ctx).apply {
            this.text = "✕"
            setTextColor(colors.ink)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f)
            gravity = Gravity.CENTER
            setOnClickListener { onCross() }
        }
        val row = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            background = editBackground(colors)
            layoutParams = cardParams()
            minimumHeight = dp(48)
            setPadding(dp(14), dp(8), dp(2), dp(6))
            addView(column, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
            addView(cross, LinearLayout.LayoutParams(dp(40), dp(40)))
        }
        editText = text
        editCounter = counter
        editCard = row
        return row
    }

    // ---------------------------------------------------------------- карточки

    /** Текст записи: ровно две строки, лишнее — многоточие. */
    private fun textCard(colors: Colors, source: String): View {
        val text = source.take(PREVIEW_CHARS).replace(spaces, " ").trim()
        return TextView(ctx).apply {
            this.text = text
            setTextColor(colors.ink)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f)
            setLines(2)
            maxLines = 2
            ellipsize = android.text.TextUtils.TruncateAt.END
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(14), dp(8), dp(14), dp(8))
            background = cardBackground(colors)
            layoutParams = cardParams()
        }
    }

    /** Картинка: крупная миниатюра (выше двух строк текста) и размер в углу. */
    private fun imageCard(colors: Colors, entry: ClipEntry): View {
        val pad = dp(3)
        val frame = FrameLayout(ctx).apply {
            background = cardBackground(colors)
            setPadding(pad, pad, pad, pad)
            layoutParams = cardParams(dp(IMAGE_HEIGHT_DP))
        }
        val image = ImageView(ctx).apply {
            scaleType = ImageView.ScaleType.CENTER_CROP
            setBackgroundColor(colors.pressed)
            clipToOutline = true
            outlineProvider = object : ViewOutlineProvider() {
                override fun getOutline(view: View, outline: Outline) {
                    outline.setRoundRect(0, 0, view.width, view.height, (CORNER_DP - 3) * density)
                }
            }
            tag = entry.id
        }
        frame.addView(image, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
        val label = TextView(ctx).apply {
            text = "${entry.width}×${entry.height}"
            setTextColor(Color.WHITE)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f)
            setPadding(dp(8), dp(2), dp(8), dp(2))
            background = GradientDrawable().apply {
                setColor(0x99000000.toInt())
                cornerRadius = dp(10).toFloat()
            }
        }
        frame.addView(
            label,
            FrameLayout.LayoutParams(FrameLayout.LayoutParams.WRAP_CONTENT, FrameLayout.LayoutParams.WRAP_CONTENT).apply {
                gravity = Gravity.BOTTOM or Gravity.END
                setMargins(0, 0, dp(6), dp(6))
            },
        )
        loadThumb(entry, image)
        return frame
    }

    /** Кнопка-действие в начале списка («Новый шаблон», «Очистить буфер»): ниже обычной карточки. */
    private fun actionCard(colors: Colors, label: String, enabled: Boolean, onClick: () -> Unit): View =
        TextView(ctx).apply {
            text = label
            setTextColor(if (enabled) colors.ink else colors.hint)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(14), 0, dp(14), 0)
            background = cardBackground(colors)
            layoutParams = cardParams(dp(40))
            if (enabled) setOnClickListener { onClick() }
        }

    /** Подсказка пустого списка. */
    private fun hintCard(colors: Colors, text: String): View =
        TextView(ctx).apply {
            this.text = text
            setTextColor(colors.hint)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
            setPadding(dp(14), dp(10), dp(14), dp(10))
            background = cardBackground(colors, pressable = false)
            layoutParams = cardParams()
        }

    private fun cardParams(height: Int = ViewGroup.LayoutParams.WRAP_CONTENT): LinearLayout.LayoutParams =
        LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, height).apply {
            setMargins(0, halfGap(), 0, halfGap())
        }

    /** Фон раскрытого поля: та же карточка, но с рамкой потолще — видно, что поле в фокусе. */
    private fun editBackground(colors: Colors): GradientDrawable =
        GradientDrawable().apply {
            setColor(colors.card)
            cornerRadius = CORNER_DP * density
            setStroke(dp(2), colors.ink)
        }

    private fun cardBackground(colors: Colors, pressable: Boolean = true): StateListDrawable {
        fun shape(fill: Int) = GradientDrawable().apply {
            setColor(fill)
            cornerRadius = CORNER_DP * density
            setStroke(dp(1), colors.stroke)
        }
        return StateListDrawable().apply {
            if (pressable) addState(intArrayOf(android.R.attr.state_pressed), shape(colors.pressed))
            addState(intArrayOf(), shape(colors.card))
        }
    }

    // ---------------------------------------------------------------- миниатюры

    private fun loadThumb(entry: ClipEntry, into: ImageView) {
        val width = menuWidth()
        val key = "${entry.id}:$width"
        thumbs.get(key)?.let {
            into.setImageBitmap(it)
            return
        }
        val file = service.clipboard.fileOf(entry)
        if (!file.isFile) return
        Thread {
            val bitmap = runCatching {
                val want = width
                var sample = 1
                while (minOf(entry.width, entry.height) / (sample * 2) >= want / 2) sample *= 2
                BitmapFactory.decodeFile(file.path, BitmapFactory.Options().apply { inSampleSize = sample })
            }.getOrNull() ?: return@Thread
            thumbs.put(key, bitmap)
            into.post { if (into.tag == entry.id) into.setImageBitmap(bitmap) }
        }.start()
    }

    // ---------------------------------------------------------------- размеры и места

    private fun dp(v: Int): Int = (v * density).toInt()

    /** Половина промежутка между карточками (px): сверху и снизу каждой карточки. */
    private fun halfGap(): Int = (GAP_DP * density / 2f).toInt()

    /** Ширина меню: правая половина экрана без полей. */
    private fun menuWidth(): Int =
        (anchorScreenWidth() * WIDTH_PART).toInt() - dp(SIDE_DP)

    private fun anchorScreenWidth(): Int {
        if (Build.VERSION.SDK_INT >= 30) {
            val w = runCatching {
                ctx.getSystemService(WindowManager::class.java).currentWindowMetrics.bounds.width()
            }.getOrDefault(0)
            if (w > 0) return w
        }
        return ctx.resources.displayMetrics.widthPixels
    }

    /** Нижняя граница меню в координатах экрана: верх клавиатуры (в плавающем режиме — верх панели). */
    private fun bottomEdge(anchor: View): Int {
        val at = IntArray(2)
        anchor.getLocationOnScreen(at)
        val panelTop = Native.panelBound(1)
        return if (panelTop >= 0) at[1] + panelTop else at[1]
    }

    private fun topInset(): Int {
        var top = 0
        if (Build.VERSION.SDK_INT >= 30) {
            top = runCatching {
                ctx.getSystemService(WindowManager::class.java).currentWindowMetrics.windowInsets
                    .getInsetsIgnoringVisibility(WindowInsets.Type.statusBars() or WindowInsets.Type.displayCutout()).top
            }.getOrDefault(0)
        }
        if (top > 0) return top
        return runCatching {
            val id = ctx.resources.getIdentifier("status_bar_height", "dimen", "android")
            if (id != 0) ctx.resources.getDimensionPixelSize(id) else 0
        }.getOrDefault(0)
    }

    /** Цвета меню — те же, что у клавиш выбранной темы клавиатуры (как color::palette в Rust). */
    private class Colors(
        val card: Int,
        val pressed: Int,
        val ink: Int,
        val hint: Int,
        val stroke: Int,
    ) {
        companion object {
            private const val DEFAULT_KEY = 0xFF3C4043.toInt()
            private const val DEFAULT_PRESSED = 0xFF5F6368.toInt()

            fun current(ctx: Context): Colors {
                val theme = Prefs.color(ctx)
                val ink = Native.clipInk()
                val key: Int
                val pressed: Int
                if (theme == 0) {
                    key = DEFAULT_KEY
                    pressed = DEFAULT_PRESSED
                } else {
                    val toward = if (Native.isLight(theme)) Color.BLACK else Color.WHITE
                    key = mix(theme, toward, 0.13f)
                    pressed = mix(theme, toward, 0.28f)
                }
                return Colors(
                    card = key or (0xFF shl 24),
                    pressed = pressed or (0xFF shl 24),
                    ink = ink,
                    hint = (ink and 0x00FFFFFF) or (0x99 shl 24),
                    stroke = (ink and 0x00FFFFFF) or (0x30 shl 24),
                )
            }

            private fun mix(a: Int, b: Int, t: Float): Int {
                fun ch(shift: Int): Int {
                    val x = (a shr shift) and 0xFF
                    val y = (b shr shift) and 0xFF
                    return (x + (y - x) * t).toInt().coerceIn(0, 255)
                }
                return Color.rgb(ch(16), ch(8), ch(0))
            }
        }
    }

    private companion object {
        /** Сколько первых символов записи идёт в предпросмотр. */
        const val PREVIEW_CHARS = 200

        /** Доля ширины экрана под меню (правая половина). */
        const val WIDTH_PART = 0.5f

        /** Отступ меню от правого края экрана и от клавиатуры (dp). */
        const val SIDE_DP = 8
        const val BOTTOM_DP = 6

        /** Промежуток между карточками (dp): в нём виден контент приложения (был 10, стал вдвое меньше). */
        const val GAP_DP = 5

        /** Знак курсора в раскрытом поле шаблона. */
        const val CURSOR = "|"
        const val CORNER_DP = 14f

        /** Высота карточки картинки (dp): заметно выше двух строк текста. */
        const val IMAGE_HEIGHT_DP = 112

        const val THUMB_CACHE = 12
        const val SETTLE_MS = 60L
    }
}
