// AGP 9.4 требует Gradle 9.6.0 и JDK 17 (см. .github/workflows/android.yml).
// Плагин Kotlin отдельно не подключается: в AGP 9 Kotlin встроен.
plugins {
    id("com.android.application") version "9.4.0" apply false
}
