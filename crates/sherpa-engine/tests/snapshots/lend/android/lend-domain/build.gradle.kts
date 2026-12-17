// sherpa: generated lend.domain/domainBuild from lend.domain@0.1.0 key 11c6d1e8f15e by android@1.0.0. Do not edit.
// lend.domain: Loans and friends
plugins {
    id("org.jetbrains.kotlin.jvm")
    id("org.jetbrains.kotlin.plugin.serialization")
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
    api(project(":sherpa-runtime"))
    testImplementation(testFixtures(project(":sherpa-runtime")))
    testImplementation("junit:junit:4.13.2")
}

tasks.register("sherpaBuild") { dependsOn("testClasses") }
tasks.register("sherpaTest") { dependsOn("test") }
