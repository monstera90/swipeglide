#!/usr/bin/env python3
# Версия: 1.0 (14.12)
"""Сборка словарей клавиатуры SwipeGlide (русский и английский).

Берёт частотные списки FrequencyWords (hermitdave, OpenSubtitles 2018, лицензия содержимого
CC-BY-SA-4.0), оставляет только нормальные слова, убирает матерные по tools/blocklist_*.txt
и пишет app/src/main/assets/dict/<язык>.txt: одна строка — «слово<TAB>частота», по убыванию частоты.
Строки, начинающиеся с «#», — комментарии (Rust-разбор их пропускает).

Правила чистки:
  * только буквы своего алфавита (в английском допустим один апостроф внутри слова: don't);
  * «ё» заменяется на «е», счётчики сливаются (в клавиатуре «е» и «ё» — одна клавиша);
  * однобуквенные слова — только настоящие (ru: а в и к о с у я; en: a i);
  * слова с одной буквой три и более раза подряд («ааа») выбрасываются;
  * слова из чёрного списка выбрасываются.

Запуск:  python3 tools/build_dict.py --out app/src/main/assets/dict
Без интернета (для проверки):  --src-ru файл.txt --src-en файл.txt   (формат «слово число»).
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


def build(lang, lines, limit):
    word_re = WORD_RE[lang]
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
        if not word_re.match(w):
            dropped_bad += 1
            continue
        if len(w) == 1 and w not in SINGLE_OK[lang]:
            dropped_bad += 1
            continue
        if TRIPLE_RE.search(w):
            dropped_bad += 1
            continue
        if any(p.search(w) for p in blocklist):
            dropped_block += 1
            continue
        freq[w] += count
    items = sorted(freq.items(), key=lambda kv: (-kv[1], kv[0]))[:limit]
    print("%s: оставлено %d, отброшено мусора %d, по чёрному списку %d"
          % (lang, len(items), dropped_bad, dropped_block))
    return items


def write(out_dir, lang, items):
    os.makedirs(out_dir, exist_ok=True)
    path = os.path.join(out_dir, lang + ".txt")
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write("# SwipeGlide: словарь %s. Источник: FrequencyWords (hermitdave), OpenSubtitles 2018, "
                "CC-BY-SA-4.0; отфильтрован tools/build_dict.py\n" % lang)
        for w, c in items:
            f.write("%s\t%d\n" % (w, c))
    print("записан %s" % path)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--out", required=True, help="папка для ru.txt и en.txt")
    ap.add_argument("--langs", default="ru,en")
    ap.add_argument("--limit", type=int, default=50000, help="максимум слов на язык")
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
            lines = read_source(overrides[lang] or SOURCES[lang])
            items = build(lang, lines, args.limit)
            if len(items) < MIN_WORDS:
                raise RuntimeError("слишком мало слов (%d): источник изменился?" % len(items))
            write(args.out, lang, items)
        except Exception as e:  # noqa: BLE001
            print("ОШИБКА (%s): %s" % (lang, e), file=sys.stderr)
            failed = True
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
