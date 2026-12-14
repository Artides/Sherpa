// Written by people: the store of the notes sample for Android. sherpa never writes here.
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "notestore"

// The port and the domain types come from the generated project, as source.
includeBuild("../../../generated/android")
