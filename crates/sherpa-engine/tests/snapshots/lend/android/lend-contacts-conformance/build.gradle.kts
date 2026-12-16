// sherpa: generated lend.contacts/conformanceBuild from lend.contacts@0.1.0 key 4eb3cd85fb96 by android@1.0.0. Do not edit.
// The contract of lend.contacts run against the module people wrote for it, native/android/contacts.
plugins {
    id("com.android.library")
}

android {
    namespace = "lend.contacts.conformance"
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
    testImplementation(project(":lend-contacts"))
    testImplementation(testFixtures(project(":lend-contacts")))
    testImplementation(project(":native-android-contacts"))
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.11.0")
}

tasks.register("sherpaBuild") { dependsOn("compileDebugUnitTestSources") }
tasks.register("sherpaTest") { dependsOn("testDebugUnitTest") }
