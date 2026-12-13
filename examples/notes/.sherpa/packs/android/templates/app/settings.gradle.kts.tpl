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

rootProject.name = "app"

// The generated project, as source.
includeBuild("..")
{{#each app.owned}}
// {{ir}}: the module people own, a build of its own.
includeBuild("../{{fromRoot}}") {
    dependencySubstitution {
        substitute(module("native:{{moduleName}}")).using(project(":"))
    }
}
{{/each}}
