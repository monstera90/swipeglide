#!/usr/bin/env python3
# Версия: 2.0 (14.12)
"""Сборка словарей клавиатуры SwipeGlide (русский и английский).

Английский: частотный список FrequencyWords (hermitdave, OpenSubtitles 2018, CC-BY-SA-4.0).
Русский: общий словарь русского языка (ru_RU из LibreOffice, А. Лебедев, лицензия типа BSD),
а частоты из полного списка FrequencyWords. В словарь попадают:
  1) 50 000 самых частых слов из субтитров (--top);
  2) все начальные формы общего словаря, даже те, которых в субтитрах нет (частота 1);
  3) слова из tools/extra_ru.txt (свежая техническая лексика);
  4) остальные словоформы общего словаря, встреченные в субтитрах, от частых к редким, до --limit.
Пишет app/src/main/assets/dict/<язык>.txt: одна строка — «слово<TAB>частота», по убыванию частоты.
Строки, начинающиеся с «#», — комментарии (Rust-разбор их пропускает).
Если общий словарь не скачался, русский собирается только из ru_50k (с предупреждением).

Правила чистки:
  * только буквы своего алфавита (в английском допустим один апостроф внутри слова: don't);
  * «ё» заменяется на «е», счётчики сливаются (в клавиатуре «е» и «ё» — одна клавиша);
  * однобуквенные слова — только настоящие (ru: а в и к о с у я; en: a i);
  * слова с одной буквой три и более раза подряд («ааа») выбрасываются;
  * слова из чёрного списка выбрасываются.

Запуск:  python3 tools/build_dict.py --out app/src/main/assets/dict
Без интернета (для проверки):  --src-ru файл.txt --src-en файл.txt   (формат «слово число»),
                               --aff-ru файл.aff --dic-ru файл.dic   (формат Hunspell).
Код возврата не 0, если какой-то язык не собрался или слов получилось подозрительно мало.
"""
import argparse
import collections
import os
import re
import sys
import time
import urllib.request

BASE = "https://raw.githubusercontent.com/hermitdave/FrequencyWords/master/content/2018"
SOURCES = {
    "ru": BASE + "/ru/ru_50k.txt",
    "en": BASE + "/en/en_50k.txt",
}
RU_FULL = BASE + "/ru/ru_full.txt"
LO = "https://raw.githubusercontent.com/LibreOffice/dictionaries/master/ru_RU"
RU_AFF = LO + "/ru_RU.aff"
RU_DIC = LO + "/ru_RU.dic"
RU_LICENSE = LO + "/README_ru_RU.txt"
# Сколько слов на язык максимум.
LIMITS = {"ru": 250000, "en": 50000}
TOP_SUBTITLES = 50000
MIN_LEMMAS = 100000
# Нижняя частота слов из tools/extra_*.txt: в субтитрах их почти нет.
EXTRA_MIN_FREQ = 20
WORD_RE = {
    "ru": re.compile(r"^[а-я]+$"),
    "en": re.compile(r"^[a-z]+(?:'[a-z]+)?$"),
}
SINGLE_OK = {"ru": set("авикосуя"), "en": set("ai")}
TRIPLE_RE = re.compile(r"(.)\1\1")
MIN_WORDS = 1000
HERE = os.path.dirname(os.path.abspath(__file__))


def normalize(word, lang):
    w = word.strip().lower()
    if lang == "ru":
        w = w.replace("ё", "е")
    else:
        w = w.replace("\u2019", "'")
    return w


def load_blocklist(lang):
    path = os.path.join(HERE, "blocklist_%s.txt" % lang)
    patterns = []
    with open(path, encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if not line or line.startswith("#"):
                continue
            patterns.append(re.compile(line))
    return patterns


def read_source(src):
    """Строки источника: локальный файл или адрес (3 попытки)."""
    if os.path.exists(src):
        with open(src, encoding="utf-8") as f:
            return f.read().splitlines()
    last = None
    for attempt in range(3):
        try:
            req = urllib.request.Request(src, headers={"User-Agent": "swipeglide-build"})
            with urllib.request.urlopen(req, timeout=60) as r:
                return r.read().decode("utf-8").splitlines()
        except Exception as e:  # noqa: BLE001 — любая сетевая ошибка → повтор
            last = e
            time.sleep(2 * (attempt + 1))
    raise RuntimeError("не удалось скачать %s: %s" % (src, last))


def acceptable(w, lang):
    """Похоже ли на нормальное слово (без учёта чёрного списка)."""
    if not WORD_RE[lang].match(w):
        return False
    if len(w) == 1 and w not in SINGLE_OK[lang]:
        return False
    return not TRIPLE_RE.search(w)


def read_frequencies(lang, lines):
    """Счётчик «слово → частота» из строк «слово число», уже без мусора и мата."""
    blocklist = load_blocklist(lang)
    freq = collections.Counter()
    dropped_bad = 0
    dropped_block = 0
    for line in lines:
        parts = line.split()
        if len(parts) != 2:
            continue
        try:
            count = int(parts[1])
        except ValueError:
            continue
        w = normalize(parts[0], lang)
        if not acceptable(w, lang):
            dropped_bad += 1
            continue
        if any(p.search(w) for p in blocklist):
            dropped_block += 1
            continue
        freq[w] += count
    print("%s: в списке частот %d слов, отброшено мусора %d, по чёрному списку %d"
          % (lang, len(freq), dropped_bad, dropped_block))
    return freq


def by_frequency(words):
    """Пары (слово, частота) по убыванию частоты."""
    return sorted(words.items(), key=lambda kv: (-kv[1], kv[0]))


def build(lang, lines, limit):
    """Словарь только из частотного списка."""
    items = by_frequency(read_frequencies(lang, lines))[:limit]
    print("%s: оставлено %d" % (lang, len(items)))
    return items


def parse_aff(lines):
    """Правила окончаний и приставок Hunspell.

    Результат: {флаг: (вид "SFX"/"PFX", можно сочетать, {(отрезать, условие): [добавки]})}.
    Поддержаны однобуквенные флаги без вложенных правил — так устроен ru_RU.
    """
    rules = {}
    for line in lines:
        parts = line.split()
        if not parts:
            continue
        if parts[0] == "FLAG":
            raise RuntimeError("формат флагов словаря изменился: %s" % line)
        if parts[0] not in ("SFX", "PFX") or len(parts) < 4:
            continue
        kind, flag = parts[0], parts[1]
        if flag not in rules:
            # Заголовок: «SFX Y Y 435».
            rules[flag] = (kind, parts[2] == "Y", {})
            continue
        strip = "" if parts[2] == "0" else parts[2]
        add = parts[3].split("/")[0]
        add = "" if add == "0" else add
        cond = parts[4] if len(parts) > 4 and not parts[4].startswith("#") else "."
        rules[flag][2].setdefault((strip, cond), []).append(add)
    compiled = {}
    for flag, (kind, cross, groups) in rules.items():
        out = []
        for (strip, cond), adds in groups.items():
            if cond == ".":
                regex = None
            elif kind == "SFX":
                regex = re.compile("(?:%s)$" % cond)
            else:
                regex = re.compile("^(?:%s)" % cond)
            out.append((strip, regex, adds))
        compiled[flag] = (kind, cross, out)
    return compiled


def apply_rules(word, kind, groups):
    """Все формы слова по правилам одного флага."""
    for strip, regex, adds in groups:
        if strip and not (word.endswith(strip) if kind == "SFX" else word.startswith(strip)):
            continue
        if regex is not None and not regex.search(word):
            continue
        if kind == "SFX":
            base = word[:len(word) - len(strip)]
            for add in adds:
                yield base + add
        else:
            base = word[len(strip):]
            for add in adds:
                yield add + base


def expand(word, flags, rules):
    """Основа и все её формы (приставка сочетается с окончанием, если оба правила это разрешают)."""
    yield word
    suffixed = []
    prefixes = []
    for flag in flags:
        if flag not in rules:
            continue
        kind, cross, groups = rules[flag]
        if kind == "PFX":
            prefixes.append((cross, groups))
            continue
        for form in apply_rules(word, kind, groups):
            yield form
            if cross:
                suffixed.append(form)
    for cross, groups in prefixes:
        yield from apply_rules(word, "PFX", groups)
        if cross:
            for form in suffixed:
                yield from apply_rules(form, "PFX", groups)


def read_hunspell(aff_lines, dic_lines, seen_in_subtitles):
    """(начальные формы, словоформы из субтитров) общего словаря."""
    rules = parse_aff(aff_lines)
    lemmas = set()
    forms = set()
    for i, line in enumerate(dic_lines):
        line = line.strip().lstrip("\ufeff")
        if not line or line.startswith("#") or (i == 0 and line.isdigit()):
            continue
        word, _, flags = line.split()[0].partition("/")
        word = word.lower()
        lemmas.add(normalize(word, "ru"))
        for form in expand(word, flags, rules):
            form = normalize(form, "ru")
            if form in seen_in_subtitles:
                forms.add(form)
    return lemmas, forms


def load_extra(lang):
    """Дополнительные слова из tools/extra_<язык>.txt (несколько слов в строке)."""
    path = os.path.join(HERE, "extra_%s.txt" % lang)
    words = set()
    if not os.path.exists(path):
        return words
    with open(path, encoding="utf-8") as f:
        for line in f:
            if not line.lstrip().startswith("#"):
                words.update(normalize(w, lang) for w in line.split())
    return words


def merge(freq, lemmas, forms, extra, limit, top):
    """Собирает словарь: ядро (частые из субтитров, начальные формы, extra) плюс словоформы."""
    blocklist = load_blocklist("ru")

    def ok(w):
        return acceptable(w, "ru") and not any(p.search(w) for p in blocklist)

    core = {w: c for w, c in by_frequency(freq)[:top]}
    for w in lemmas:
        if w not in core and ok(w):
            core[w] = freq.get(w, 1)
    for w in extra:
        if ok(w):
            core[w] = max(freq.get(w, 0), EXTRA_MIN_FREQ)
    items = by_frequency(core)[:limit]
    rest = {w: freq[w] for w in forms if w not in core and w in freq}
    added = by_frequency(rest)[:max(0, limit - len(items))]
    print("ru: ядро %d, добавлено словоформ %d из %d найденных" % (len(items), len(added), len(rest)))
    return sorted(items + added, key=lambda kv: (-kv[1], kv[0]))


def build_ru(args, limit):
    """Русский словарь: общий словарь + частоты субтитров."""
    lines = read_source(args.src_ru or RU_FULL)
    freq = read_frequencies("ru", lines)
    aff = read_source(args.aff_ru or RU_AFF)
    dic = read_source(args.dic_ru or RU_DIC)
    lemmas, forms = read_hunspell(aff, dic, freq)
    if len(lemmas) < args.min_lemmas:
        raise RuntimeError("в общем словаре всего %d основ: источник изменился?" % len(lemmas))
    return merge(freq, lemmas, forms, load_extra("ru"), limit, args.top)


def write_license(out_dir):
    """Текст лицензии общего словаря кладётся в APK рядом с ним (этого требует BSD)."""
    try:
        text = "\n".join(read_source(RU_LICENSE))
        with open(os.path.join(out_dir, "LICENSE_ru_RU.txt"), "w", encoding="utf-8") as f:
            f.write(text + "\n")
    except Exception as e:  # noqa: BLE001
        print("::warning::не удалось приложить лицензию ru_RU: %s" % e)


def write(out_dir, lang, items, general=False):
    os.makedirs(out_dir, exist_ok=True)
    path = os.path.join(out_dir, lang + ".txt")
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write("# SwipeGlide: словарь %s. Источник: FrequencyWords (hermitdave), OpenSubtitles 2018, "
                "CC-BY-SA-4.0; отфильтрован tools/build_dict.py\n" % lang)
        if general:
            f.write("# Слова: ru_RU (LibreOffice), Copyright (c) 1997-2008 Alexander I. Lebedev, "
                    "изменён; лицензия — LICENSE_ru_RU.txt\n")
        for w, c in items:
            f.write("%s\t%d\n" % (w, c))
    print("записан %s" % path)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--out", required=True, help="папка для ru.txt и en.txt")
    ap.add_argument("--langs", default="ru,en")
    ap.add_argument("--limit", type=int, help="максимум слов на язык (по умолчанию ru 250000, en 50000)")
    ap.add_argument("--top", type=int, default=TOP_SUBTITLES, help="частые слова субтитров без проверки по словарю")
    ap.add_argument("--min-lemmas", type=int, default=MIN_LEMMAS, help=argparse.SUPPRESS)
    ap.add_argument("--aff-ru", help="локальный ru_RU.aff")
    ap.add_argument("--dic-ru", help="локальный ru_RU.dic")
    ap.add_argument("--src-ru", help="локальный файл вместо скачивания")
    ap.add_argument("--src-en", help="локальный файл вместо скачивания")
    args = ap.parse_args()

    overrides = {"ru": args.src_ru, "en": args.src_en}
    failed = False
    for lang in [x.strip() for x in args.langs.split(",") if x.strip()]:
        if lang not in SOURCES:
            print("неизвестный язык: %s" % lang, file=sys.stderr)
            failed = True
            continue
        try:
            limit = args.limit or LIMITS[lang]
            items = None
            general = False
            if lang == "ru":
                try:
                    items = build_ru(args, limit)
                    general = True
                except Exception as e:  # noqa: BLE001 — лучше маленький словарь, чем никакого
                    print("::warning::общий русский словарь не собран (%s), беру только субтитры" % e)
            if items is None:
                lines = read_source(overrides[lang] or SOURCES[lang])
                items = build(lang, lines, limit)
            if len(items) < MIN_WORDS:
                raise RuntimeError("слишком мало слов (%d): источник изменился?" % len(items))
            write(args.out, lang, items, general)
            if general and not args.dic_ru:
                write_license(args.out)
        except Exception as e:  # noqa: BLE001
            print("ОШИБКА (%s): %s" % (lang, e), file=sys.stderr)
            failed = True
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
