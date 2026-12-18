// The plugins of every module, at the versions of the pack, and how tests report: one line per
// test, with what it prints, every time. Each module builds in its own `build/` folder.
plugins {
    id("com.android.library") version "{{ pack.platform.agp }}" apply false
    id("org.jetbrains.kotlin.jvm") version "{{ pack.platform.kotlin }}" apply false
    id("org.jetbrains.kotlin.plugin.serialization") version "{{ pack.platform.kotlin }}" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "{{ pack.platform.kotlin }}" apply false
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
