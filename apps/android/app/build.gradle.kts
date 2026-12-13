import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.serialization")
}

// release 签名配置从本地 keystore.properties 读取；该文件不进版本库。
// CI 未注入密钥时保持未签名 release 构建，避免把凭证提交到仓库。
val keystoreProperties = Properties().apply {
    val file = rootProject.file("keystore.properties")
    if (file.exists()) load(file.inputStream())
}
val hasReleaseSigning = keystoreProperties.isNotEmpty()

android {
    namespace = "com.example.mistaka"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.example.mistaka"
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"
    }

    signingConfigs {
        create("release") {
            if (hasReleaseSigning) {
                storeFile = rootProject.file(
                    keystoreProperties.getProperty("storeFile") ?: "keystore/mistaka-release.jks"
                )
                storePassword = keystoreProperties.getProperty("storePassword")
                    ?: error("keystore.properties 缺少 storePassword")
                keyAlias = keystoreProperties.getProperty("keyAlias") ?: "mistaka"
                keyPassword = keystoreProperties.getProperty("keyPassword")
                    ?: error("keystore.properties 缺少 keyPassword")
            }
        }
    }

    buildTypes {
        getByName("release") {
            if (hasReleaseSigning) {
                signingConfig = signingConfigs.getByName("release")
            }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }

    buildFeatures { compose = true }
    composeOptions { kotlinCompilerExtensionVersion = "1.5.14" }

    packaging {
        resources { excludes += setOf("/META-INF/{AL2.0,LGPL2.1}") }
    }
}

dependencies {
    implementation("androidx.core:core-ktx:1.13.1")
    implementation("androidx.activity:activity-compose:1.9.0")
    implementation(platform("androidx.compose:compose-bom:2024.06.00"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-core")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.8.1")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.8.1")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.6.3")
    // UniFFI Kotlin 绑定底层用 JNA；Android 必须用 @aar 变体。
    implementation("net.java.dev.jna:jna:5.17.0@aar")
    implementation("androidx.annotation:annotation:1.8.2")
    // OCR：bundled 中文模型随 APK 打包，不声明 INTERNET、不依赖 Play 服务下载。
    implementation("com.google.mlkit:text-recognition:16.0.1")
    implementation("com.google.mlkit:text-recognition-chinese:16.0.1")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-play-services:1.8.1")
    implementation("androidx.exifinterface:exifinterface:1.3.7")
}
