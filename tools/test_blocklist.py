#!/usr/bin/env python3
# Версия: 1.0 (14.12)
"""Проверка чёрных списков (tools/blocklist_*.txt): мат должен отсекаться, обычные слова — оставаться.

Запуск:  python3 tools/test_blocklist.py
Код возврата не 0, если какое-то слово из BLOCK прошло или слово из KEEP отсеклось.
Нашли лишнее в подсказках — добавьте слово в BLOCK и правьте шаблон; задели обычное слово — в KEEP.
Слова пишем так же, как их видит build_dict.py: нижний регистр, «ё» → «е».
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from build_dict import load_blocklist  # noqa: E402

BLOCK = {
    "ru": """
хуй хуя хуе хуем хуев хуевый хуета хуесос хуйня хуйло нахуй нехуй похуй охуеть охуел охуенно охуительно
хуи хули пох нах нахер похер хер хера хером херня херь хернёй херовый нахрен похрен хренов хрень охренеть
охренел хренотень
пизда пизде пиздец пиздеть пиздабол пиздюк пиздатый распиздяй спиздил пздц
блядь блять бля блядский блядина блядун
ебать ебал ебаный ебанутый ебанул ебашить ебаться ебись еби ебу ебет ебем ебут еблан ебло ебля ебучий ебырь
заебал заебись заебали заебись уебок уебан выебать наебал наебать подъебать разъебать проебал доебался
отъебись поебать поебень съебал съебаться объебать
долбоеб долбаеб
говно говна говном говнюк говняный говнистый гавно гавнюк дерьмо дерьма дерьмовый
жопа жопу жопой жопе жопы жополиз жопный
срать срал срала срали насрать посрать засранец засранка сраный сраная срань срака срач обосрать просрать
срет срут
ссать ссал ссала ссали поссать обоссать ссыт ссышь ссыкун ссаный ссаки
пердеть пердит пердеж пердун пердак
бздеть бздеж дристать дристун
трахать трахал трахнул потрахать трахается
минет минета минетчик елда елдак
пидор пидорас пидар пидр педик педики педрила педераст гомосек
мудак мудаки мудила мудень мудозвон муди мудя мудей
залупа залупить гондон гандон кандон шлюха шлюхи шалава шмара курва курвы падла падлу
сука суки суку суке сукин сучара сучь сучий сучья манда манду мандавошка дрочить дрочила ублюдок мразь мрази
""",
    "en": """
fuck fucking motherfucker fucked shit bullshit shitty horseshit cunt bitch bitches asshole assholes dick dicks
dickhead whore slut sluts nigga nigger faggot fag pussy wank wanker twat bollocks prick pricks ass asses
piss pissed pissing cock cocks cocksucker tit tits titty titties cum cumming cumshot jizz dildo dildos
handjob blowjob arse arsehole douche douchebag turd turds skank boner boners nutsack ballsack
retard retarded tranny trannies dyke dykes spic spics
""",
}

KEEP = {
    "ru": """
хлеб хлеба себе себя себестоимость небо небеса требовать требует потребитель потребление употреблять
употребление вебинар хулиган хулиганить мудрый мудрость мудрец объем объемный херувим херес
ребенок ребята ребро серебро серебряный лебедь учебник учеба учебный необходимо
сразу срам срамить сравнить сравнение сражение срок сроки средний среда средство срезать срастись
ссора ссориться ссылка ссылаться ссуда ссадина ссыпать ссутулиться
сретение трахея трахеи гавань говор говорить говорящий дерево деревня деревья дерзкий дерзость
жонглер жонглировать жизнь жить желание жалко жарко журнал жирный
перед передать перегонять перевод пердикка пергамент
минута минус минимум миневр минерал министр
хрен хрена хрену хреном хрене
дрожать дрова драться дрейф дробь дрянь
бляха блин блины тварь сволочь урод идиот дурак дебил лох
сучка сук сучок сучки сукно сукновал
падать падаль падение
педикюр педагог педаль педиатр педант
пиво пицца писать писатель пистолет письмо
хулиганы хулу худой худо худший хуже
елка елочка ель еда ели ехать ехал ем ест
курс курсы курить курьер курица куртка курорт
шлем шляпа шланг шлюз шарф
муж мужик мужчина муха мух мука мудреный
мандарин манд мандат манера
похож похоже похоть
конец кончить кончается
секс сосать сосед сосна
""",
    "en": """
class classic glass grass pass passage assassin assume assess assist massive embassy bass
shell shift shirt shot shoe show hit hits bit bite
dictionary dictate dickens cocktail cockpit cockroach peacock hancock
title titan titanic cumin cucumber cumbersome document circumstance
hello hell damn crap pizza 
analysis analyst scunthorpe penistone arsenal parse parsed
retarding dyed dyer spice spicy spiced
""",
}


def main():
    bad = 0
    for lang in ("ru", "en"):
        patterns = load_blocklist(lang)

        def blocked(w):
            return any(p.search(w) for p in patterns)

        for w in BLOCK[lang].split():
            if not blocked(w):
                print("[%s] ПРОШЛО, а должно быть отсечено: %s" % (lang, w))
                bad += 1
        for w in KEEP[lang].split():
            if blocked(w):
                hits = [p.pattern for p in patterns if p.search(w)]
                print("[%s] ОТСЕЧЕНО, а должно остаться: %s  (шаблон: %s)" % (lang, w, ", ".join(hits)))
                bad += 1
    if bad:
        print("ошибок: %d" % bad)
        return 1
    print("чёрные списки: всё в порядке")
    return 0


if __name__ == "__main__":
    sys.exit(main())
