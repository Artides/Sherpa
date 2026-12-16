// sherpa: generated lend.reminders/conformanceBuild from lend.reminders@0.1.0 key 0505c094b0c8 by android@1.0.0. Do not edit.
// The contract of lend.reminders run against the module people wrote for it, native/android/reminders.
plugins {
    id("com.android.library")
}

android {
    namespace = "lend.reminders.conformance"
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

dependencies {
    testImplementation(project(":lend-reminders"))
    testImplementation(testFixtures(project(":lend-reminders")))
    testImplementation(project(":native-android-reminders"))
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.11.0")
}

tasks.register("sherpaBuild") { dependsOn("compileDebugUnitTestSources") }
tasks.register("sherpaTest") { dependsOn("testDebugUnitTest") }
