{{header}}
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

rootProject.name = "sherpa-generated"
{{#if usesWire}}
include(":sherpa-runtime")
{{/if}}
{{#each modules}}
include(":{{slug}}")
{{/each}}
