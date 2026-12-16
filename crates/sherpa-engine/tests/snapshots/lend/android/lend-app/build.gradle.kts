// sherpa: generated lend.app/appBuild from lend.app@0.1.0 key be33cc845485 by android@1.0.0. Do not edit.
// lend.app: Lend
plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.plugin.serialization")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "lend.app"
    compileSdk = 37

    defaultConfig {
        minSdk = 26
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    testOptions {
        unitTests.isReturnDefaultValues = true
    }
}

kotlin {
    explicitApi()
}

dependencies {
    api(project(":sherpa-runtime"))
    api(project(":lend-loans"))
    api(project(":lend-friends"))
    api(project(":lend-loan-store"))
    api(project(":lend-reminders"))
    api(project(":lend-contacts"))
    api(project(":lend-clock"))
    implementation(project(":native-android-clock"))
    implementation(project(":native-android-contacts"))
    implementation(project(":native-android-reminders"))
    implementation(project(":native-android-loanstore"))
    api(platform("androidx.compose:compose-bom:2026.09.00"))
    api("androidx.compose.runtime:runtime")
    api("androidx.compose.ui:ui")
    implementation("androidx.compose.material3:material3")
    testImplementation(testFixtures(project(":sherpa-runtime")))
    testImplementation(testFixtures(project(":lend-loan-store")))
    testImplementation(testFixtures(project(":lend-reminders")))
    testImplementation(testFixtures(project(":lend-contacts")))
    testImplementation(testFixtures(project(":lend-clock")))
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.11.0")
}

tasks.register("sherpaBuild") { dependsOn("assembleDebug", "compileDebugUnitTestSources") }
tasks.register("sherpaTest") { dependsOn("testDebugUnitTest") }
