// Written by people: the Android app that hosts the step-counter pilot. sherpa never writes here.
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

rootProject.name = "steps-host"

// The generated project, as source: the composition root and everything under it.
includeBuild("../../generated/android")
// The step sensor people write against the generated port.
includeBuild("../../native/android/stepsensor") {
    dependencySubstitution {
        substitute(module("steps:stepsensor")).using(project(":"))
    }
}
