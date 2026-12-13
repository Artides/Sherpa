{{header}}
// The consumer app of {{library.name}} (M17): an app the engine writes and never ships. It finds the library as an outsider
// would, in the local Maven repository the staging put beside it ({work}/m2), and nowhere else: never its sources.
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
        maven { url = uri("../m2") }
        google()
        mavenCentral()
    }
}

rootProject.name = "consumer"
