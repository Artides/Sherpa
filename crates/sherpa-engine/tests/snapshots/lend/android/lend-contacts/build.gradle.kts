// Generated lend.contacts/portBuild from lend.contacts@0.1.0 key 46e0c88b55b9 by android@1.0.0. Do not edit.
// lend.contacts: Contacts. Its test fixtures hold the scripted fake the features'
// tests use and the contract kit an implementation passes.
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
    api(project(":app-runtime"))
    testFixturesApi(testFixtures(project(":app-runtime")))
}

tasks.register("verifyBuild") { dependsOn("testClasses", "testFixturesClasses") }
tasks.register("verifyTests") { dependsOn("test") }
