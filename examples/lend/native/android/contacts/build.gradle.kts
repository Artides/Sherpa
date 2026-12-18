// The phone's contact picker, for lend.contacts: one contact's name and an opaque reference.
plugins {
    id("com.android.library")
}

android {
    namespace = "lend.device.contacts"
    compileSdk = 37
    resourcePrefix = "lend_device_contacts_"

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
    api(project(":lend-contacts"))
}
