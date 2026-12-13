{{header}}
// The library {{library.name}} (M17): a Gradle build of its own, like the app's, with the generated build and each module
// people own included as source. `sherpa` stages it with every module it needs into a local Maven repository.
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

rootProject.name = "{{app.slug}}-library"

// The generated project, as source.
includeBuild("..")
{{#each library.owned}}
// {{ir}}: the module people own, a build of its own.
includeBuild("../{{fromRoot}}") {
    dependencySubstitution {
        substitute(module("native:{{moduleName}}")).using(project(":"))
    }
}
{{/each}}
