plugins {
    id("com.android.application")
}

// Версия и подпись приходят из workflow (docs/ANDROID_BUILD.md).
val sgVersionCode: Int = (project.findProperty("versionCode") as String?)?.toIntOrNull() ?: 1
val sgVersionName: String = (project.findProperty("versionName") as String?) ?: "0.0.0"
val sgKeystoreFile: String? = System.getenv("KEYSTORE_FILE")
// Репозиторий для самообновления («владелец/имя»): передаёт workflow, локально можно не задавать.
val sgGithubRepo: String = ((project.findProperty("githubRepo") as String?) ?: "").replace("\"", "")

android {
    namespace = "com.swipeglide"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.swipeglide"
        minSdk = 24
        targetSdk = 36
        versionCode = sgVersionCode
        versionName = sgVersionName
        buildConfigField("String", "GITHUB_REPO", "\"$sgGithubRepo\"")
    }

    buildFeatures {
        buildConfig = true
    }

    signingConfigs {
        if (sgKeystoreFile != null) {
            create("release") {
                storeFile = file(sgKeystoreFile)
                storePassword = System.getenv("KEYSTORE_PASSWORD")
                keyAlias = System.getenv("KEY_ALIAS")
                keyPassword = System.getenv("KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        getByName("release") {
            isMinifyEnabled = false
            if (sgKeystoreFile != null) {
                signingConfig = signingConfigs.getByName("release")
            }
        }
    }

    packaging {
        jniLibs {
            // Движок ищет библиотеки NPU в обычной папке на диске (Backend.NPU(nativeLibraryDir)), а не внутри APK:
            // без распаковки при установке папка осталась бы пустой.
            useLegacyPackaging = true
            // Модели для NPU скомпилированы заранее, плагин-компилятор нужен только для компиляции на устройстве.
            excludes += "**/libLiteRtCompilerPlugin_MediaTek.so"
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    // Локальная нейросеть (модели .litertlm). 0.16.1 собирается с Kotlin 2.2+; 0.17 и новее требуют Kotlin 2.3+.
    implementation("com.google.ai.edge.litertlm:litertlm-android:0.16.1")
    // Библиотека связи с NPU MediaTek (libLiteRtDispatch_MediaTek.so): без неё Backend.NPU на Dimensity не запустится.
    implementation("com.google.ai.edge.litert:litert-npu-runtime-mediatek:2.3.2")
}
