// sherpa: generated lend.loan-store/conformanceBuild from lend.loan-store@0.1.0 key eb0639ee28e1 by android@1.0.0. Do not edit.
// The contract of lend.loan-store run against the module people wrote for it, native/android/loanstore.
plugins {
    id("com.android.library")
}

android {
    namespace = "lend.loanstore.conformance"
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
    testImplementation(project(":lend-loan-store"))
    testImplementation(testFixtures(project(":lend-loan-store")))
    testImplementation(project(":native-android-loanstore"))
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.11.0")
}

tasks.register("sherpaBuild") { dependsOn("compileDebugUnitTestSources") }
tasks.register("sherpaTest") { dependsOn("testDebugUnitTest") }
