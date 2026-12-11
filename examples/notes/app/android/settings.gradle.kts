// Written by people: the Android app that hosts the notes sample. sherpa never writes here.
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

rootProject.name = "notes-host"

// The generated project, as source: the composition root and everything under it.
includeBuild("../../generated/android")
// The store people wrote against the generated port.
includeBuild("../../native/android/notestore") {
    dependencySubstitution {
        substitute(module("notes:notestore")).using(project(":"))
    }
}
