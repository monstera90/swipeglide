# Сборка APK клавиатуры SwipeGlide (GitHub Actions)

Версия: 1.2 (13.12)

## Секреты репозитория
Settings → Secrets and variables → Actions → New repository secret. Секреты у каждого репозитория свои: из bible-tracker они не переносятся.

| Секрет | Что это |
|---|---|
| `KEYSTORE_PASSWORD` | пароль ключа, случайный, не короче 20 символов |
| `KEY_PASSWORD` | то же значение, что `KEYSTORE_PASSWORD` (формат PKCS12) |
| `KEY_ALIAS` | имя ключа, например `swipeglide` |
| `KEYSTORE_BASE64` | сам ключ в base64 — создаётся workflow «Android keystore (разово)» |

Порядок: создать три первых секрета → Actions → «Android keystore (разово)» → Run workflow → скачать артефакт `keystore_base64.txt` → вставить его содержимое в секрет `KEYSTORE_BASE64` → сохранить копию файла ВНЕ GitHub (потеряете — клавиатуру придётся ставить заново) → удалить артефакт.

## Подпись в проекте (app/build.gradle.kts)
```kotlin
val ltVersionCode: Int = (project.findProperty("versionCode") as String?)?.toIntOrNull() ?: 1
val ltVersionName: String = (project.findProperty("versionName") as String?) ?: "0.0.0"
val ltKeystoreFile: String? = System.getenv("KEYSTORE_FILE")

android {
    defaultConfig {
        versionCode = ltVersionCode
        versionName = ltVersionName
    }
    signingConfigs {
        if (ltKeystoreFile != null) {
            create("release") {
                storeFile = file(ltKeystoreFile)
                storePassword = System.getenv("KEYSTORE_PASSWORD")
                keyAlias = System.getenv("KEY_ALIAS")
                keyPassword = System.getenv("KEY_PASSWORD")
            }
        }
    }
    buildTypes {
        getByName("release") {
            if (ltKeystoreFile != null) signingConfig = signingConfigs.getByName("release")
        }
    }
}
```

## Запуск и ссылка на APK
Сборка идёт на каждый пуш в `main` (в том числе на коммит `fixit.zip` из приложения), по тегу `v*` и вручную. Готовый файл всегда лежит по одному адресу:
`https://github.com/<owner>/<repo>/releases/latest/download/SwipeGlide.apk`

Версия: файл `VERSION` в корне (например `1.0`) + номер запуска.

## Обновление из самого приложения
Workflow вшивает адрес репозитория в APK (`-PgithubRepo=<владелец>/<репозиторий>` → `BuildConfig.GITHUB_REPO`). Экран-помощник (`SettingsActivity`) при каждом открытии и по кнопке «Проверить обновления» (`Updater.kt`) спрашивает у GitHub последний релиз, сравнивает номер сборки из текста релиза («versionCode N») с установленным и, если релиз новее, скачивает `SwipeGlide.apk` в сессию системного установщика. Подпись у всех сборок одна (общий keystore), поэтому система ставит новую версию поверх старой.

Что нужно знать:
- Первую сборку с этой функцией придётся поставить вручную; дальше обновления идут из приложения.
- Один раз Android спросит разрешение «Установка неизвестных приложений» для SwipeGlide. Само окно подтверждения установки система показывает всегда (полностью тихая установка без root невозможна).
- Репозиторий должен быть публичным: проверка идёт без токена. Приложению нужны разрешения INTERNET и REQUEST_INSTALL_PACKAGES.

## Rust-часть
Вся логика клавиатуры (раскладка, касания, Shift, повтор Backspace, отрисовка, экран-помощник) написана на Rust: папка `rust/`, библиотека `libswipeglide.so`. Kotlin остался только в виде обязательных для Android оболочек (Service, View, Activity) в `app/src/main/java/com/swipeglide`: система создаёт их по имени из манифеста, а они вызывают функции из Rust.

Workflow сам ставит Rust с целями Android, собирает библиотеку через `cargo-ndk` в `app/src/main/jniLibs/` (папка в `.gitignore`) и только потом запускает Gradle. Локально то же самое:
```
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo install cargo-ndk
cd rust
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o ../app/src/main/jniLibs build --release
```
Тесты логики (без телефона): `cd rust && cargo test`.
