// AGP 9.4 требует Gradle 9.6.0 и JDK 17 (см. .github/workflows/android.yml).
// Плагин Kotlin отдельно не подключается (org.jetbrains.kotlin.android не применять): в AGP 9 Kotlin встроен.
// Но встроенный Kotlin 2.2 не читает LiteRT-LM 0.17 и новее (метаданные Kotlin 2.4, нужен компилятор 2.3+),
// поэтому версию Kotlin поднимает этот classpath: AGP берёт её отсюда.
buildscript {
    repositories {
        google()
        mavenCentral()
    }
    dependencies {
        classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.3.21")
    }
}

plugins {
    id("com.android.application") version "9.4.0" apply false
}
