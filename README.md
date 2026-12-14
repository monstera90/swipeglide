# swipeglide
Версия: 1.0 (14.12)

Мобильная клавиатура для Android. Вся логика написана на Rust.

## Устройство
- `rust/` — библиотека `libswipeglide.so`: раскладки русская и английская (`layout.rs`), состояние и касания, язык по свайпу на пробеле, «ё»/«ъ» долгим нажатием (`keyboard.rs`, тесты: `cargo test`), словари (`dictionary.rs`), JNI и отрисовка (`android.rs`), экран-помощник (`settings.rs`).
- `app/src/main/java/com/swipeglide/` — тонкие Kotlin-оболочки (Service, View, Activity): Android создаёт эти классы по имени из манифеста, поэтому без них не обойтись. Они только передают события в Rust.
- `tools/` — сборка словарей (`build_dict.py`) и чёрные списки мата; см. `docs/DICTIONARIES.md`.
- Сборка APK — GitHub Actions, см. `docs/ANDROID_BUILD.md`.
