package com.swipeglide

enum class KeyKind { CHAR, SHIFT, BACKSPACE, SPACE, ENTER, TO_SYMBOLS, TO_LETTERS, SPACER }

/** weight — ширина клавиши относительно остальных в ряду. */
data class Key(
    val label: String,
    val kind: KeyKind = KeyKind.CHAR,
    val weight: Float = 1f,
)

/** Раскладки. Сумма весов в каждом ряду = 10. */
object KeyboardLayouts {

    private fun chars(s: String): List<Key> = s.map { Key(it.toString()) }

    private fun spacer(weight: Float): Key = Key("", KeyKind.SPACER, weight)

    private fun backspace(): Key = Key("⌫", KeyKind.BACKSPACE, 1.5f)

    private fun bottomRow(toggleLabel: String, toggleKind: KeyKind): List<Key> = listOf(
        Key(toggleLabel, toggleKind, 1.5f),
        Key(","),
        Key(" ", KeyKind.SPACE, 5f),
        Key("."),
        Key("⏎", KeyKind.ENTER, 1.5f),
    )

    val letters: List<List<Key>> = listOf(
        chars("qwertyuiop"),
        listOf(spacer(0.5f)) + chars("asdfghjkl") + listOf(spacer(0.5f)),
        listOf(Key("⇧", KeyKind.SHIFT, 1.5f)) + chars("zxcvbnm") + listOf(backspace()),
        bottomRow("?123", KeyKind.TO_SYMBOLS),
    )

    val symbols: List<List<Key>> = listOf(
        chars("1234567890"),
        chars("@#\$%&-+()/"),
        listOf(spacer(1.5f)) + chars("*\"':;!?") + listOf(backspace()),
        bottomRow("ABC", KeyKind.TO_LETTERS),
    )
}
