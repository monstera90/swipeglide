#!/usr/bin/env python3
# Версия: 1.0 (14.12)
"""Проверка tools/build_dict.py на маленьких данных, без интернета.

Запуск:  python3 tools/test_build_dict.py
"""
import os
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import build_dict as bd  # noqa: E402

AFF = """SET UTF-8
SFX A Y 3
SFX A 0 а [^ь]
SFX A 0 ом [^ь]
SFX A ь я ь
PFX B Y 1
PFX B 0 не .
""".splitlines()
DIC = """4
сервер/A
конь/A
умный/B
Ёж
""".splitlines()


class BuildDictTest(unittest.TestCase):
    def test_expand(self):
        rules = bd.parse_aff(AFF)
        self.assertEqual(set(bd.expand("сервер", "A", rules)), {"сервер", "сервера", "сервером"})
        self.assertEqual(set(bd.expand("конь", "A", rules)), {"конь", "коня"})
        self.assertEqual(set(bd.expand("умный", "B", rules)), {"умный", "неумный"})
        self.assertIn("несервера", set(bd.expand("сервер", "AB", rules)))

    def test_read_hunspell(self):
        lemmas, forms = bd.read_hunspell(AFF, DIC, {"сервером", "коня", "чужое"})
        self.assertEqual(lemmas, {"сервер", "конь", "умный", "еж"})
        self.assertEqual(forms, {"сервером", "коня"})

    def test_merge(self):
        freq = {"привет": 900, "сервером": 5, "коня": 7, "конь": 50}
        items = bd.merge(freq, {"сервер", "конь"}, {"сервером", "коня"}, {"коммит"}, limit=5, top=1)
        got = dict(items)
        self.assertEqual(got["привет"], 900)
        self.assertEqual(got["сервер"], 1)
        self.assertEqual(got["конь"], 50)
        self.assertEqual(got["коммит"], bd.EXTRA_MIN_FREQ)
        self.assertIn("коня", got)
        self.assertNotIn("сервером", got)  # не влезло в limit: реже, чем «коня»
        self.assertEqual([c for _, c in items], sorted(got.values(), reverse=True))

    def test_script_end_to_end(self):
        letters = "абвгдежзик"
        words = [a + b + c + "а" for a in letters for b in letters for c in letters][:1200]
        with tempfile.TemporaryDirectory() as tmp:
            def put(name, lines):
                path = os.path.join(tmp, name)
                with open(path, "w", encoding="utf-8") as f:
                    f.write("\n".join(lines) + "\n")
                return path
            src = put("freq.txt", ["%s %d" % (w, 2000 - i) for i, w in enumerate(words)])
            script = os.path.join(bd.HERE, "build_dict.py")
            subprocess.run([sys.executable, script, "--out", tmp, "--langs", "ru", "--src-ru", src,
                            "--aff-ru", put("a.aff", AFF), "--dic-ru", put("a.dic", DIC),
                            "--min-lemmas", "1"], check=True, capture_output=True)
            with open(os.path.join(tmp, "ru.txt"), encoding="utf-8") as f:
                text = f.read()
            self.assertIn("\nсервер\t1\n", text)
            self.assertIn("Lebedev", text)


if __name__ == "__main__":
    unittest.main()
