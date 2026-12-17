package com.swipeglide
// Версия: 1.0 (17.12)

/**
 * Трёхстороннее слияние для синхронизации. Без Android и без часов: сравниваются три состояния —
 * [base] (то, о чём устройства договорились в прошлый раз), локальное и удалённое. Поэтому
 * добавление отличается от удаления, а расхождение времени на телефонах ни на что не влияет.
 */
data class SyncState(
    /** «код языка<TAB>слово» → сколько раз набрано. */
    val words: Map<String, Int> = emptyMap(),
    val templates: List<String> = emptyList(),
    val prompts: Map<String, String> = emptyMap(),
    val settings: Map<String, String> = emptyMap(),
)

object SyncMerge {

    fun merge(base: SyncState, local: SyncState, remote: SyncState): SyncState = SyncState(
        // Слово набирали на обоих: складываем приросты счётчика.
        words = map(base.words, local.words, remote.words) { b, l, r ->
            if (b == null) maxOf(l, r) else maxOf(1, l + r - b)
        },
        templates = list(base.templates, local.templates, remote.templates),
        prompts = map(base.prompts, local.prompts, remote.prompts) { b, l, r -> if (b == null) r else l },
        settings = map(base.settings, local.settings, remote.settings) { b, l, r -> if (b == null) r else l },
    )

    /**
     * Изменилась только одна сторона — берём её. Изменили обе: удаление проигрывает правке,
     * две разные правки решает [conflict]. При первой встрече (нет base) настройки берутся из файла,
     * чтобы новое устройство не затёрло уже настроенное.
     */
    private fun <V : Any> map(
        base: Map<String, V>,
        local: Map<String, V>,
        remote: Map<String, V>,
        conflict: (V?, V, V) -> V,
    ): Map<String, V> {
        val out = LinkedHashMap<String, V>()
        for (key in LinkedHashSet<String>().apply { addAll(local.keys); addAll(remote.keys) }) {
            val b = base[key]
            val l = local[key]
            val r = remote[key]
            val value = when {
                l == r -> l
                l == b -> r
                r == b -> l
                l == null -> r
                r == null -> l
                else -> conflict(b, l, r)
            }
            if (value != null) out[key] = value
        }
        return out
    }

    /** Шаблоны сравниваются по тексту: новые с обеих сторон остаются, удалённые на одной — уходят. */
    private fun list(base: List<String>, local: List<String>, remote: List<String>): List<String> {
        val b = base.toHashSet()
        val l = local.toHashSet()
        val r = remote.toHashSet()
        // Порядок — того, кто список менял.
        val ordered = if (local == base) remote + local else local + remote
        return ordered.distinct().filter { (it in l && it in r) || it !in b }
    }
}
