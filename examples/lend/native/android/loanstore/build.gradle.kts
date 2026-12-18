// The loans and friends kept on this device, for lend.loan-store, in one JSON file.
plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.plugin.serialization")
}

android {
    namespace = "lend.device.loanstore"
    compileSdk = 37
    resourcePrefix = "lend_device_loanstore_"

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
    api(project(":lend-loan-store"))
}
