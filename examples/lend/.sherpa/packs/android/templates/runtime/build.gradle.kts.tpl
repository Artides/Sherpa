// The runtime of the generated modules: the wire format of the IR's values (main), and the
// scripted ports and observation lines of the tests (test fixtures).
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
    api("org.jetbrains.kotlinx:kotlinx-serialization-json:{{ pack.platform.serialization }}")
    api("org.jetbrains.kotlinx:kotlinx-coroutines-core:{{ pack.platform.coroutines }}")
}

tasks.register("verifyBuild") { dependsOn("testClasses", "testFixturesClasses") }
tasks.register("verifyTests") { dependsOn("test") }
