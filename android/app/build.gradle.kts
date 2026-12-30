import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "io.github.andrewmbx.materialmic"
    // Material 3 1.5.x (Expressive APIs) requires compileSdk 37 and AGP 9.1 or newer.
    compileSdk = 37

    defaultConfig {
        applicationId = "io.github.andrewmbx.materialmic"
        minSdk = 30
        targetSdk = 36
        versionCode = 65
        versionName = "0.1.0"
        manifestPlaceholders["appLabel"] = "@string/app_name"
        // The commit a CI build is from, for the nightly update channel (empty in a local build).
        buildConfigField("String", "BUILD", "\"${System.getenv("GITHUB_SHA")?.take(7).orEmpty()}\"")
    }

    // The debug key is public on purpose and lives in the repository. Every CI build is then
    // signed with the same key, so a new APK installs over the old one without uninstalling.
    signingConfigs {
        getByName("debug") {
            storeFile = file("debug.keystore")
            storePassword = "android"
            keyAlias = "androiddebugkey"
            keyPassword = "android"
        }
        // Releases and nightly builds are signed with the project's private key, which only GitHub Actions has
        // (the MM_* variables come from repository secrets, see .github/workflows). Anywhere else (a local
        // build, a pull request) it falls back to the public debug key, like before.
        create("release") {
            val keystore = System.getenv("MM_KEYSTORE")
            if (!keystore.isNullOrBlank() && file(keystore).exists()) {
                storeFile = file(keystore)
                storePassword = System.getenv("MM_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("MM_KEY_ALIAS")
                keyPassword = System.getenv("MM_KEY_PASSWORD")
            } else {
                storeFile = file("debug.keystore")
                storePassword = "android"
                keyAlias = "androiddebugkey"
                keyPassword = "android"
            }
        }
    }

    buildTypes {
        debug {
            applicationIdSuffix = ".debug"
            versionNameSuffix = "-debug"
            manifestPlaceholders["appLabel"] = "Material Mic (debug)"
        }
        release {
            signingConfig = signingConfigs.getByName("release")
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    packaging {
        resources {
            excludes += setOf("/META-INF/{AL2.0,LGPL2.1}", "META-INF/INDEX.LIST", "META-INF/DEPENDENCIES")
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

dependencies {
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.foundation)
    implementation(libs.androidx.compose.material3)
    implementation(libs.kotlinx.coroutines.android)
    // A second way to find the PC on the network, for when Android's own search misses it.
    implementation("org.jmdns:jmdns:3.5.9")
    // Reads the PC's QR code inside the app: Google's scanner module (no camera permission, no code of ours).
    implementation("com.google.android.gms:play-services-code-scanner:16.1.0")

    testImplementation(libs.junit)
}
