{{header}}
plugins {
    id("org.jetbrains.kotlin.jvm")
    id("org.jetbrains.kotlin.plugin.serialization")
}

kotlin {
    explicitApi()
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_{{platform.jvm}})
    }
}

java {
    sourceCompatibility = JavaVersion.VERSION_{{platform.jvm}}
    targetCompatibility = JavaVersion.VERSION_{{platform.jvm}}
}

dependencies {
    api("org.jetbrains.kotlinx:kotlinx-serialization-json:1.7.3")
}

tasks.register("sherpaBuild") { dependsOn("classes") }
tasks.register("sherpaTest") { dependsOn("test") }
