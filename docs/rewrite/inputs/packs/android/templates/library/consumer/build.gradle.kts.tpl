{{header}}
plugins {
    id("com.android.application") version "{{platform.agp}}"
    id("org.jetbrains.kotlin.android") version "{{platform.kotlin}}"
    id("org.jetbrains.kotlin.plugin.compose") version "{{platform.kotlin}}"
}

android {
    namespace = "sherpa.consumer"
    compileSdk = {{platform.targetSdk}}

    defaultConfig {
        applicationId = "local.sherpa.consumer"
        minSdk = {{platform.minSdk}}
        targetSdk = {{platform.targetSdk}}
        versionCode = 1
        versionName = "0.0.0"
    }

    buildFeatures {
        compose = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_{{platform.jvm}}
        targetCompatibility = JavaVersion.VERSION_{{platform.jvm}}
    }

    testOptions {
        unitTests.isReturnDefaultValues = true
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_{{platform.jvm}})
    }
}

tasks.withType<Test>().configureEach {
    // The engine reads what the contract run on the consumer's own implementation prints.
    outputs.upToDateWhen { false }
    testLogging {
        events("passed", "failed", "skipped")
        showStandardStreams = true
    }
}

dependencies {
    // The library, staged as it is published: the one dependency on sherpa's code.
    implementation("sherpa.stage:{{app.slug}}-library:0.0.0-stage")
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation(platform("androidx.compose:compose-bom:2024.12.01"))
    implementation("androidx.compose.material3:material3")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.9.0")
}
