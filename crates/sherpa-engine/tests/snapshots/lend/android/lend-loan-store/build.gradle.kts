// sherpa: generated lend.loan-store/portBuild from lend.loan-store@0.1.0 key cfd9b38ef4ea by android@1.0.0. Do not edit.
// lend.loan-store: Loan store. Its test fixtures hold the scripted fake the features'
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
    api(project(":sherpa-runtime"))
    api(project(":lend-domain"))
    testFixturesApi(testFixtures(project(":sherpa-runtime")))
}

tasks.register("sherpaBuild") { dependsOn("testClasses", "testFixturesClasses") }
tasks.register("sherpaTest") { dependsOn("test") }
