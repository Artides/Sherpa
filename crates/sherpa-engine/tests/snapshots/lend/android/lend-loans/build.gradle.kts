// Generated lend.loans/featureBuild from lend.loans@0.1.0 key 05ae84687d93 by android@1.0.0. Do not edit.
// lend.loans: Loans
plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.plugin.serialization")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "lend.loans"
    compileSdk = 37
    resourcePrefix = "lend_loans_"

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
    api(project(":app-runtime"))
    api(project(":lend-domain"))
    api(project(":lend-loan-store"))
    api(project(":lend-reminders"))
    api(project(":lend-clock"))
    api(platform("androidx.compose:compose-bom:2026.09.00"))
    api("androidx.compose.runtime:runtime")
    api("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    testImplementation(testFixtures(project(":app-runtime")))
    testImplementation(testFixtures(project(":lend-loan-store")))
    testImplementation(testFixtures(project(":lend-reminders")))
    testImplementation(testFixtures(project(":lend-clock")))
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.11.0")
}

tasks.register("verifyBuild") { dependsOn("assembleDebug", "compileDebugUnitTestSources") }
tasks.register("verifyTests") { dependsOn("testDebugUnitTest") }
