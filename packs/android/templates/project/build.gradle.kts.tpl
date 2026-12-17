// The plugins of every module, at the versions of the pack; where every module builds, outside the
// generated tree, in the project's build cache; and how tests report: one line per test, with what
// it prints, every time.
plugins {
    id("com.android.library") version "{{ pack.platform.agp }}" apply false
    id("org.jetbrains.kotlin.jvm") version "{{ pack.platform.kotlin }}" apply false
    id("org.jetbrains.kotlin.plugin.serialization") version "{{ pack.platform.kotlin }}" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "{{ pack.platform.kotlin }}" apply false
}

allprojects {
    layout.buildDirectory = rootDir.resolve("../../.sherpa/cache/build/android/gradle" + path.replace(':', '/'))
}

subprojects {
    tasks.withType<Test>().configureEach {
        outputs.upToDateWhen { false }
        testLogging {
            events("passed", "failed", "skipped")
            showStandardStreams = true
            exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
        }
    }
}
