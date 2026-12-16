{% import "templates/macros.tpl" as m %}
// {{ file.id }}: {{ file.data.title }}. Its test fixtures hold the scripted fake the features'
// tests use and the contract kit an implementation passes.
plugins {
    id("org.jetbrains.kotlin.jvm")
    id("org.jetbrains.kotlin.plugin.serialization")
    `java-test-fixtures`
}

java {
    sourceCompatibility = JavaVersion.VERSION_{{ pack.platform.jvm }}
    targetCompatibility = JavaVersion.VERSION_{{ pack.platform.jvm }}
}

kotlin {
    explicitApi()
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_{{ pack.platform.jvm }})
    }
}

dependencies {
    api(project(":sherpa-runtime"))
{{ m.project_deps(file) }}    testFixturesApi(testFixtures(project(":sherpa-runtime")))
}

tasks.register("sherpaBuild") { dependsOn("testClasses", "testFixturesClasses") }
tasks.register("sherpaTest") { dependsOn("test") }
