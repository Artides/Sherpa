// sherpa: generated lend.clock/conformanceBuild from lend.clock@0.1.0 key 8b3bdfe9d299 by android@1.0.0. Do not edit.
// The contract of lend.clock run against the module people wrote for it, native/android/clock.
plugins {
    id("com.android.library")
}

android {
    namespace = "lend.clock.conformance"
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
    testImplementation(project(":lend-clock"))
    testImplementation(testFixtures(project(":lend-clock")))
    testImplementation(project(":native-android-clock"))
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.11.0")
}

tasks.register("sherpaBuild") { dependsOn("compileDebugUnitTestSources") }
tasks.register("sherpaTest") { dependsOn("testDebugUnitTest") }
