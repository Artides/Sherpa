// Generated workspace/rootBuild from project key 1ef5158e4de2 by android@1.0.0. Do not edit.
// The plugins of every module, at the versions of the pack, and how tests report: one line per
// test, with what it prints, every time. Each module builds in its own `build/` folder.
plugins {
    id("com.android.library") version "9.5.3" apply false
    id("org.jetbrains.kotlin.jvm") version "2.5.0" apply false
    id("org.jetbrains.kotlin.plugin.serialization") version "2.5.0" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.5.0" apply false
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
