// Версия: 1.3 (15.12)
//! SwipeGlide — клавиатура для Android, вся логика на Rust.
//!
//! * `layout`   — раскладки (русская и английская буквы, символы), язык.
//! * `color`    — палитра клавиатуры и выбор цвета (круг и бегунок).
//! * `icons`    — значки кнопок меню настроек (шестерёнка, плавающий режим), рисуются в пикселях.
//! * `dictionary` — словари (разбор файлов, хранилище в процессе).
//! * `decoder`  — декодер свайпа: траектория пальца → слово из словаря.
//! * `keyboard` — состояние, геометрия, мультитач, Shift, повтор Backspace.
//!   Не зависит от Android, покрыт тестами (`cargo test` в папке `rust/`).
//! * `android`  — JNI: отрисовка на Canvas, касания, отправка текста в поле ввода.
//! * `settings` — экран-помощник (включить клавиатуру, выбрать, проверить набор).
//!
//! Kotlin-часть (`app/src/main/java/com/swipeglide`) — только обязательные для
//! Android классы-оболочки (Service, View, Activity): система создаёт их по имени
//! из манифеста, и каждая строка там просто вызывает функцию из этой библиотеки.

pub mod color;
pub mod decoder;
pub mod dictionary;
pub mod icons;
pub mod keyboard;
pub mod layout;

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
mod settings;
