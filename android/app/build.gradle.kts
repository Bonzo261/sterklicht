plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "nl.sterklicht.telefoon"
    compileSdk = 36

    defaultConfig {
        applicationId = "nl.sterklicht.telefoon"
        minSdk = 26
        targetSdk = 36
        // bouwen.sh geeft deze mee; met de hand gebouwd heet het 0.1.0.
        versionName = (project.findProperty("versie") as String?) ?: "0.1.0"
        versionCode = ((project.findProperty("nummer") as String?) ?: "1").toInt()
    }

    buildTypes {
        release {
            // Nog geen vaste sleutel: een release krijgt voorlopig de testsleutel.
            signingConfig = signingConfigs.getByName("debug")
            isMinifyEnabled = false
        }
    }

    // De kern ingepakt in de APK: een veel kleinere download.
    packaging {
        jniLibs.useLegacyPackaging = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
    }
}
