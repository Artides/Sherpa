// The phone's clock, for lend.clock: the time in UTC.
plugins {
    id("com.android.library")
}

android {
    namespace = "lend.device.clock"
    compileSdk = 37
    resourcePrefix = "lend_device_clock_"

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
    api(project(":lend-clock"))
}
