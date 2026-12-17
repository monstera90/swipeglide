package com.swipeglide
// Версия: 1.0 (17.12)

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.graphics.Outline
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.StateListDrawable
import android.os.Build
import android.util.LruCache
import android.util.TypedValue
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.View
import android.view.ViewGroup
import android.view.ViewOutlineProvider
import android.view.WindowInsets
import android.view.WindowManager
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
 * Нажатие по карточке — вставить; удержание — удалить запись буфера / открыть редактор шаблона.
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

    /** Показать меню [kind] над клавиатурой [anchor] (вид клавиатуры на экране). Прежнее меню заменяется. */
    fun show(anchor: View, kind: Kind) {
        close()
        if (!anchor.isAttachedToWindow || anchor.windowToken == null) return
        this.anchor = anchor
        this.kind = kind

        val colors = Colors.current(ctx)
        val content = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            val p = dp(GAP_DP / 2)
            setPadding(0, p, 0, p)
        }
        when (kind) {
            Kind.CLIPBOARD -> fillClipboard(content, colors)
            Kind.TEMPLATES -> fillTemplates(content, colors)
        }

        val width = menuWidth()
        val bottomEdge = bottomEdge(anchor)
        val topEdge = topInset() + dp(8)
        val maxHeight = (bottomEdge - topEdge).coerceAtLeast(dp(80))

        val scroll = ScrollView(ctx).apply {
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

        val window = PopupWindow(scroll, width, height).apply {
            isFocusable = false
            isTouchable = true
            isOutsideTouchable = false
            isClippingEnabled = false
            if (Build.VERSION.SDK_INT >= 29) isTouchModal = false
        }
        val x = anchorScreenWidth() - width - dp(SIDE_DP)
        val y = bottomEdge - height - dp(BOTTOM_DP)
        try {
            window.showAtLocation(anchor, Gravity.TOP or Gravity.START, x, y)
        } catch (e: RuntimeException) {
            return
        }
        popup = window
        // Откуда считается отступ у окна, прикреплённого к окну клавиатуры, зависит от версии системы:
        // после первой раскладки смотрим, где окно оказалось на самом деле, и сдвигаем.
        scroll.post {
            if (popup !== window) return@post
            val at = IntArray(2)
            scroll.getLocationOnScreen(at)
            val dx = x - at[0]
            val dy = y - at[1]
            if (dx != 0 || dy != 0) {
                runCatching { window.update(x + dx, y + dy, width, height) }
                scroll.postDelayed({ scroll.alpha = 1f }, SETTLE_MS)
            } else {
                scroll.alpha = 1f
            }
        }
    }

    /** Содержимое изменилось (буфер, шаблоны): перестроить открытое меню. */
    fun refresh() {
        val view = anchor ?: return
        val shown = kind ?: return
        if (popup == null) return
        show(view, shown)
    }

    fun close() {
        popup?.let { runCatching { it.dismiss() } }
        popup = null
        anchor = null
        kind = null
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
        for (i in entries.indices) {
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
        root.addView(actionCard(colors, "＋  Новый шаблон", enabled = true) {
            close()
            service.onTemplateAdd()
        })
        if (texts.isEmpty()) {
            root.addView(
                hintCard(
                    colors,
                    "Здесь будут ваши шаблоны сообщений (до ${TemplateStore.MAX}). Нажать — вставить, удержать — изменить.",
                ),
            )
            return
        }
        for (i in texts.indices) {
            val card = textCard(colors, texts[i])
            card.setOnClickListener {
                close()
                service.onTemplatePaste(i)
            }
            card.setOnLongClickListener {
                it.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
                close()
                service.onTemplateEdit(i)
                true
            }
            root.addView(card)
        }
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
            setMargins(0, dp(GAP_DP / 2), 0, dp(GAP_DP / 2))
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

        /** Промежуток между карточками (dp): в нём виден контент приложения. */
        const val GAP_DP = 10
        const val CORNER_DP = 14f

        /** Высота карточки картинки (dp): заметно выше двух строк текста. */
        const val IMAGE_HEIGHT_DP = 112

        const val THUMB_CACHE = 12
        const val SETTLE_MS = 60L
    }
}
