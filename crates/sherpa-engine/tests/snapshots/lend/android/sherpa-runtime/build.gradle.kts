// sherpa: generated workspace/runtimeBuild from project key 209892b17a7e by android@1.0.0. Do not edit.
// The runtime of the generated modules: the wire format of the IR's values (main), and the
// scripted ports and observation lines of the tests (test fixtures).
plugins {
    id("org.jetbrains.kotlin.jvm")
    id("org.jetbrains.kotlin.plugin.serialization")
    `java-test-fixtures`
}

java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}

kotlin {
    explicitApi()
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
    }
}

dependencies {
    api("org.jetbrains.kotlinx:kotlinx-serialization-json:1.11.0")
    api("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.11.0")
}

tasks.register("sherpaBuild") { dependsOn("testClasses", "testFixturesClasses") }
tasks.register("sherpaTest") { dependsOn("test") }
