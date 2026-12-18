package com.swipeglide
// Версия: 1.0 (18.12)

import android.text.Editable
import android.text.Selection
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.TextWatcher
import android.view.KeyEvent
import android.view.View
import android.view.inputmethod.BaseInputConnection
import android.view.inputmethod.ExtractedText
import android.view.inputmethod.ExtractedTextRequest
import kotlin.math.abs

/**
 * Поле ввода шаблона прямо в меню над клавиатурой. Пока шаблон правится, всё, что набирает клавиатура
 * (буквы, свайп-слова, Backspace, вставка), уходит не в приложение, а сюда: [SwipeGlideService]
 * отдаёт это соединение вместо настоящего. Текст живёт в [editable], его рисует [PanelOverlay].
 *
 * Длина ограничена [max] символами: лишнее при вводе и вставке отрезается (и один раз за ввод вызывается [onLimit]).
 * Переводы строк заменяются пробелами; Enter завершает правку ([onDone]).
 */
class TemplateInput(
    target: View,
    private val editable: SpannableStringBuilder,
    private val max: Int,
    private val onChange: () -> Unit,
    private val onLimit: () -> Unit,
    private val onDone: () -> Unit,
) : BaseInputConnection(target, true) {

    init {
        if (Selection.getSelectionEnd(editable) < 0) Selection.setSelection(editable, editable.length)
        editable.setSpan(
            object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
                override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
                override fun afterTextChanged(s: Editable?) = onChange()
            },
            0,
            editable.length,
            Spanned.SPAN_INCLUSIVE_INCLUSIVE,
        )
    }

    override fun getEditable(): Editable = editable

    /** Сколько символов ещё влезает с учётом того, что вставка заменит выделение или набираемое слово. */
    private fun room(): Int {
        var a = BaseInputConnection.getComposingSpanStart(editable)
        var b = BaseInputConnection.getComposingSpanEnd(editable)
        if (a < 0 || b < 0) {
            a = Selection.getSelectionStart(editable)
            b = Selection.getSelectionEnd(editable)
        }
        val replaced = if (a < 0 || b < 0) 0 else abs(b - a)
        return (max - (editable.length - replaced)).coerceAtLeast(0)
    }

    private fun fit(text: CharSequence?): CharSequence? {
        if (text == null) return null
        val flat = text.toString().replace("\r\n", " ").replace('\n', ' ').replace('\r', ' ')
        val room = room()
        if (flat.length <= room) return flat
        onLimit()
        return flat.substring(0, room)
    }

    override fun commitText(text: CharSequence?, newCursorPosition: Int): Boolean =
        super.commitText(fit(text), newCursorPosition)

    override fun setComposingText(text: CharSequence?, newCursorPosition: Int): Boolean =
        super.setComposingText(fit(text), newCursorPosition)

    override fun setSelection(start: Int, end: Int): Boolean {
        val ok = super.setSelection(start, end)
        onChange()
        return ok
    }

    override fun performEditorAction(editorAction: Int): Boolean {
        onDone()
        return true
    }

    override fun getExtractedText(request: ExtractedTextRequest?, flags: Int): ExtractedText =
        ExtractedText().apply {
            text = editable.toString()
            startOffset = 0
            partialStartOffset = -1
            partialEndOffset = -1
            selectionStart = Selection.getSelectionStart(editable).coerceAtLeast(0)
            selectionEnd = Selection.getSelectionEnd(editable).coerceAtLeast(0)
        }

    /** Клавиши, которые клавиатура шлёт как события (Backspace, Enter, стрелки), правят этот же текст. */
    override fun sendKeyEvent(event: KeyEvent): Boolean {
        if (event.action != KeyEvent.ACTION_DOWN) return true
        val start = Selection.getSelectionStart(editable).coerceAtLeast(0)
        val end = Selection.getSelectionEnd(editable).coerceAtLeast(0)
        val lo = minOf(start, end)
        val hi = maxOf(start, end)
        when (event.keyCode) {
            KeyEvent.KEYCODE_DEL -> when {
                hi > lo -> editable.delete(lo, hi)
                lo > 0 -> editable.delete(lo - charBefore(lo), lo)
            }
            KeyEvent.KEYCODE_FORWARD_DEL -> when {
                hi > lo -> editable.delete(lo, hi)
                hi < editable.length -> editable.delete(hi, hi + 1)
            }
            KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER -> onDone()
            KeyEvent.KEYCODE_DPAD_LEFT -> {
                Selection.setSelection(editable, (lo - 1).coerceAtLeast(0))
                onChange()
            }
            KeyEvent.KEYCODE_DPAD_RIGHT -> {
                Selection.setSelection(editable, (hi + 1).coerceAtMost(editable.length))
                onChange()
            }
            else -> {
                val code = event.unicodeChar
                if (code > 0) commitText(String(Character.toChars(code)), 1)
            }
        }
        return true
    }

    /** Сколько символов стереть перед позицией: 2, если там пара суррогатов (эмодзи). */
    private fun charBefore(pos: Int): Int =
        if (pos >= 2 && Character.isLowSurrogate(editable[pos - 1]) && Character.isHighSurrogate(editable[pos - 2])) 2 else 1
}
