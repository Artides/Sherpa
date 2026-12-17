// sherpa: generated workspace/settings from project key df455c17987e by android@1.0.0. Do not edit.
// The generated build: the runtime, one module per IR file, a conformance module per port, and
// the modules people own under native/android/.
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

check(GradleVersion.current() >= GradleVersion.version("9.8.1")) {
    "the generated build needs Gradle 9.8.1 or later, not ${GradleVersion.current().version}"
}

rootProject.name = "sherpa-generated"

include(":sherpa-runtime")
include(":lend-app")
include(":lend-clock")
include(":lend-clock-conformance")
include(":lend-contacts")
include(":lend-contacts-conformance")
include(":lend-domain")
include(":lend-friends")
include(":lend-loan-store")
include(":lend-loan-store-conformance")
include(":lend-loans")
include(":lend-reminders")
include(":lend-reminders-conformance")

// Each folder under native/android/ with a build file is a module people own, named
// `:native-android-` and its path in kebab case: `native/android/loanstore` is
// `:native-android-loanstore`.
val native = settingsDir.resolve("../../native/android").normalize()
native.walkTopDown()
    .onEnter { it.name != "build" && !it.name.startsWith(".") }
    .filter { it != native && it.resolve("build.gradle.kts").isFile }
    .sortedBy { it.invariantSeparatorsPath }
    .forEach { folder ->
        val words = folder.relativeTo(native).invariantSeparatorsPath.lowercase()
            .split(Regex("[^a-z0-9]+")).filter { it.isNotEmpty() }
        val name = ":native-android-" + words.joinToString("-")
        include(name)
        project(name).projectDir = folder
    }
