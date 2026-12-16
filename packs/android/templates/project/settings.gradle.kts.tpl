// The generated build: the runtime, one module per IR file, a conformance module per port, and
// the modules people own under native/{{ pack.target }}/.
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

check(GradleVersion.current() >= GradleVersion.version("{{ pack.platform.gradle }}")) {
    "the generated build needs Gradle {{ pack.platform.gradle }} or later, not ${GradleVersion.current().version}"
}

rootProject.name = "sherpa-generated"

include(":sherpa-runtime")
{% for f in project.files %}
include(":{{ f.id | kebab }}")
{% if f.kind == "port" %}
include(":{{ f.id | kebab }}-conformance")
{% endif %}
{% endfor %}

// Each folder under native/{{ pack.target }}/ with a build file is a module people own, named
// `:native-{{ pack.target }}-` and its path in kebab case: `native/{{ pack.target }}/loanstore` is
// `:native-{{ pack.target }}-loanstore`.
val native = settingsDir.resolve("../../native/{{ pack.target }}").normalize()
native.walkTopDown()
    .onEnter { it.name != "build" && !it.name.startsWith(".") }
    .filter { it != native && it.resolve("build.gradle.kts").isFile }
    .sortedBy { it.invariantSeparatorsPath }
    .forEach { folder ->
        val words = folder.relativeTo(native).invariantSeparatorsPath.lowercase()
            .split(Regex("[^a-z0-9]+")).filter { it.isNotEmpty() }
        val name = ":native-{{ pack.target }}-" + words.joinToString("-")
        include(name)
        project(name).projectDir = folder
    }
