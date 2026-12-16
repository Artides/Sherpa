{{header}}
import java.util.Properties

plugins {
    id("com.android.application") version "{{platform.agp}}"
    id("org.jetbrains.kotlin.android") version "{{platform.kotlin}}"
    id("org.jetbrains.kotlin.plugin.compose") version "{{platform.kotlin}}"
}

// The identity and the version, from the release record (release.properties): never edited by hand.
val release = Properties().apply { file("release.properties").inputStream().use { load(it) } }

android {
    namespace = "generated.{{ir.package}}.main"
    compileSdk = {{platform.targetSdk}}

    defaultConfig {
        applicationId = release.getProperty("appId.release")
        minSdk = {{platform.minSdk}}
        targetSdk = {{platform.targetSdk}}
        // A store wants a build of at least 1; the placeholder of an app with no release record is 0.
        versionCode = release.getProperty("versionCode").toInt().coerceAtLeast(1)
        versionName = release.getProperty("versionName")
    }

    androidResources {
        generateLocaleConfig = true
    }

    buildTypes {
        debug {
            applicationIdSuffix = release.getProperty("appId.debugSuffix")
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
        }
    }

    buildFeatures {
        compose = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_{{platform.jvm}}
        targetCompatibility = JavaVersion.VERSION_{{platform.jvm}}
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_{{platform.jvm}})
    }
}

dependencies {
    implementation(group = "generated", name = "{{app.slug}}")
{{#each app.owned}}
    implementation(group = "native", name = "{{moduleName}}")
{{/each}}
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation(platform("androidx.compose:compose-bom:2024.12.01"))
    implementation("androidx.compose.material3:material3")
}
