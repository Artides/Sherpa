{{header}}
plugins {
    id("com.android.library") version "{{platform.agp}}" apply false
    id("org.jetbrains.kotlin.android") version "{{platform.kotlin}}" apply false
    id("org.jetbrains.kotlin.jvm") version "{{platform.kotlin}}" apply false
    id("org.jetbrains.kotlin.plugin.serialization") version "{{platform.kotlin}}" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "{{platform.kotlin}}" apply false
}

val ktlint: Configuration by configurations.creating

dependencies {
    ktlint("com.pinterest.ktlint:ktlint-cli:1.5.0") {
        attributes { attribute(Bundling.BUNDLING_ATTRIBUTE, objects.named(Bundling.EXTERNAL)) }
    }
}

// Formats (-Pformat=true) or checks the files named in -Pfiles, separated by commas.
tasks.register<JavaExec>("ktlintFiles") {
    classpath = ktlint
    mainClass.set("com.pinterest.ktlint.Main")
    jvmArgs("--add-opens=java.base/java.lang=ALL-UNNAMED")
    val files = (project.findProperty("files") as String? ?: "").split(",").filter { it.isNotBlank() }
    args(listOfNotNull(if (project.findProperty("format") == "true") "--format" else null, "--relative") + files)
    onlyIf { files.isNotEmpty() }
}

subprojects {
    group = "generated"

    tasks.withType<Test>().configureEach {
        // The engine reads one line per test, so a test always runs and always reports.
        outputs.upToDateWhen { false }
        testLogging {
            events("passed", "failed", "skipped")
            showStandardStreams = true
            exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
            showStackTraces = false
        }
    }
}
