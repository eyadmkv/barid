plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "com.barid.spike"
    compileSdk = 34

    defaultConfig {
        applicationId = "com.barid.spike"
        minSdk = 26
        targetSdk = 34
        versionCode = 2
        versionName = "0.2-spike"
    }

    signingConfigs {
        create("release") {
            // The one long-lived Barid key. CI materialises it from repository secrets;
            // it is never committed, because this repository is public.
            val storePath = System.getenv("BARID_KEYSTORE_PATH")
            if (storePath != null) {
                storeFile = file(storePath)
                storePassword = System.getenv("BARID_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("BARID_KEY_ALIAS") ?: "barid"
                keyPassword = System.getenv("BARID_KEYSTORE_PASSWORD")
            }
        }
    }

    buildTypes {
        debug {
            isMinifyEnabled = false
        }
        release {
            isMinifyEnabled = false
            // Same key every build, so a new APK installs over the previous one.
            if (System.getenv("BARID_KEYSTORE_PATH") != null) {
                signingConfig = signingConfigs.getByName("release")
            }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    // The golden vectors live in spike/wire and are read by both the Rust tests and
    // these JVM tests, so the two encoders cannot drift apart unnoticed.
    sourceSets["test"].resources.srcDir("../../wire")
}

tasks.withType<Test>().configureEach {
    testLogging {
        events("passed", "failed", "skipped")
    }
}

dependencies {
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20240303")
}
