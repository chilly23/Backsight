import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// The same key as the Flutter version, which is where the file and the keystore stay.
val flutterAndroid = rootDir.resolve("../../app/android")
val signingFile = flutterAndroid.resolve("key.properties")
val signing = Properties().apply {
    if (signingFile.exists()) signingFile.inputStream().use { load(it) }
}

android {
    namespace = "app.backsight.mobile"
    compileSdk = 36

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        // Its own ID, so that both versions fit on one phone.
        applicationId = "app.backsight.egui"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "1.0.0"
    }

    signingConfigs {
        if (signingFile.exists()) {
            create("release") {
                storeFile = flutterAndroid.resolve("app").resolve(signing.getProperty("storeFile"))
                storePassword = signing.getProperty("storePassword")
                keyAlias = signing.getProperty("keyAlias")
                keyPassword = signing.getProperty("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            signingConfig = signingConfigs.findByName("release")
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
        }
    }

    // The dependency block is encrypted for Google Play and opaque to everyone else.
    dependenciesInfo {
        includeInApk = false
        includeInBundle = false
    }

    lint {
        abortOnError = true
        checkReleaseBuilds = false
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

// Never let a release fall back to debug keys or leave unsigned.
val releaseOutputs = setOf("assembleRelease", "bundleRelease", "packageRelease", "signReleaseBundle")
gradle.taskGraph.whenReady {
    if (!signingFile.exists() && allTasks.any { it.project == project && it.name in releaseOutputs }) {
        throw GradleException(
            "Release signing is not set up: app/android/key.properties is missing. " +
                "It needs storeFile, storePassword, keyAlias and keyPassword.",
        )
    }
}
