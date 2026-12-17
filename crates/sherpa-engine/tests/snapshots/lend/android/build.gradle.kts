// sherpa: generated workspace/rootBuild from project key 3d941ba709d0 by android@1.0.0. Do not edit.
// The plugins of every module, at the versions of the pack; where every module builds, outside the
// generated tree, in the project's build cache; and how tests report: one line per test, with what
// it prints, every time.
plugins {
    id("com.android.library") version "9.5.3" apply false
    id("org.jetbrains.kotlin.jvm") version "2.5.0" apply false
    id("org.jetbrains.kotlin.plugin.serialization") version "2.5.0" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.5.0" apply false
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
