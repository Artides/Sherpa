{{header}}
plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.serialization")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "generated.{{ir.package}}"
    compileSdk = {{platform.compileSdk}}

    defaultConfig {
        minSdk = {{platform.minSdk}}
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
{{#if viewTests}}
        // The view tests compose the screens under Robolectric, which reads the app's resources (0100).
        unitTests.isIncludeAndroidResources = true
{{/if}}
    }
}

kotlin {
    explicitApi()
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_{{platform.jvm}})
    }
}

dependencies {
{{#if usesWire}}
    api(project(":sherpa-runtime"))
{{/if}}
{{#each requires}}
    api(project(":{{slug}}"))
{{/each}}
    api("org.jetbrains.kotlinx:kotlinx-serialization-json:1.7.3")
    api("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.9.0")
    api("androidx.lifecycle:lifecycle-viewmodel:2.8.7")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.8.7")
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.navigation:navigation-compose:2.8.5")
    implementation(platform("androidx.compose:compose-bom:2024.12.01"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.animation:animation")
    implementation("androidx.compose.material3:material3")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.9.0")
{{#if viewTests}}
    testImplementation(platform("androidx.compose:compose-bom:2024.12.01"))
    testImplementation("androidx.compose.ui:ui-test-junit4")
    testImplementation("org.robolectric:robolectric:4.18.1")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
{{/if}}
}

tasks.register("sherpaBuild") { dependsOn("compileDebugUnitTestKotlin") }
tasks.register("sherpaTest") { dependsOn("testDebugUnitTest") }
