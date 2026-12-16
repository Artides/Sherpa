{% import "templates/macros.tpl" as m %}
// {{ file.id }}: {{ file.data.title }}
plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.plugin.serialization")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "{{ file.id | segments('.') }}"
    compileSdk = {{ pack.platform.compileSdk }}
    resourcePrefix = "{{ file.id | segments('_') }}_"

    defaultConfig {
        minSdk = {{ pack.platform.minSdk }}
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_{{ pack.platform.jvm }}
        targetCompatibility = JavaVersion.VERSION_{{ pack.platform.jvm }}
    }

    testOptions {
        unitTests.isReturnDefaultValues = true
    }
}

kotlin {
    explicitApi()
}

dependencies {
    api(project(":sherpa-runtime"))
{{ m.project_deps(file) }}    api(platform("androidx.compose:compose-bom:{{ pack.platform.composeBom }}"))
    api("androidx.compose.runtime:runtime")
    api("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    testImplementation(testFixtures(project(":sherpa-runtime")))
{{ m.fake_deps(file) }}    testImplementation("junit:junit:{{ pack.platform.junit }}")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:{{ pack.platform.coroutines }}")
}

tasks.register("sherpaBuild") { dependsOn("assembleDebug", "compileDebugUnitTestSources") }
tasks.register("sherpaTest") { dependsOn("testDebugUnitTest") }
