# swipeglide
Мобильная клавиатура для Android. Вся логика написана на Rust.

## Устройство
- `rust/` — библиотека `libswipeglide.so`: раскладки (`layout.rs`), состояние и касания (`keyboard.rs`, тесты: `cargo test`), JNI и отрисовка (`android.rs`), экран-помощник (`settings.rs`).
- `app/src/main/java/com/swipeglide/` — тонкие Kotlin-оболочки (Service, View, Activity): Android создаёт эти классы по имени из манифеста, поэтому без них не обойтись. Они только передают события в Rust.
- Сборка APK — GitHub Actions, см. `docs/ANDROID_BUILD.md`.
