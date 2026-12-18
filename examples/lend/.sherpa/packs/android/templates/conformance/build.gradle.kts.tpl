{% set impl = file.data.implementations[pack.target] if file.data.implementations is defined and pack.target in file.data.implementations else none %}
// The contract of {{ file.id }} run against the module people wrote for it{% if impl %}, {{ impl.module }}{% endif %}.
plugins {
    id("com.android.library")
}

android {
    namespace = "{{ file.id | segments('.') }}.conformance"
    compileSdk = {{ pack.platform.compileSdk }}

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

dependencies {
    testImplementation(project(":{{ file.id | kebab }}"))
    testImplementation(testFixtures(project(":{{ file.id | kebab }}")))
{% if impl %}
    testImplementation(project(":{{ impl.module | kebab }}"))
{% endif %}
    testImplementation("junit:junit:{{ pack.platform.junit }}")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:{{ pack.platform.coroutines }}")
}

tasks.register("verifyBuild") { dependsOn("compileDebugUnitTestSources") }
tasks.register("verifyTests") { dependsOn("testDebugUnitTest") }
