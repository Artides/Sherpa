// The phone's notifications, for lend.reminders: one reminder at 09:00 on a loan's due date.
plugins {
    id("com.android.library")
}

android {
    namespace = "lend.device.reminders"
    compileSdk = 37
    resourcePrefix = "lend_device_reminders_"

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
    api(project(":lend-reminders"))
}
