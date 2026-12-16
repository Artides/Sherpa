{% import "templates/macros.tpl" as m %}
// {{ file.id }}: {{ file.data.title }}
plugins {
    id("org.jetbrains.kotlin.jvm")
    id("org.jetbrains.kotlin.plugin.serialization")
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
{{ m.project_deps(file) }}    testImplementation(testFixtures(project(":sherpa-runtime")))
    testImplementation("junit:junit:{{ pack.platform.junit }}")
}

tasks.register("sherpaBuild") { dependsOn("testClasses") }
tasks.register("sherpaTest") { dependsOn("test") }
