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
    api(project(":app-runtime"))
{{ m.project_deps(file) }}    testImplementation(testFixtures(project(":app-runtime")))
    testImplementation("junit:junit:{{ pack.platform.junit }}")
}

tasks.register("verifyBuild") { dependsOn("testClasses") }
tasks.register("verifyTests") { dependsOn("test") }
