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
{{#if usesWire}}
    api(project(":sherpa-runtime"))
{{/if}}
{{#each requires}}
    api(project(":{{slug}}"))
{{/each}}
    api("org.jetbrains.kotlinx:kotlinx-serialization-json:1.7.3")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.9.0")
}

tasks.register("sherpaBuild") { dependsOn("testClasses") }
tasks.register("sherpaTest") { dependsOn("test") }
