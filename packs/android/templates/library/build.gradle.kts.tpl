{{header}}
// The library {{library.name}} as it is published (M17): an Android library whose one source is the wiring entry, with the
// modules of its surface as api dependencies, the permissions its ports need in its own manifest, and a POM. The coordinates
// and the version come from release.properties, which the release record writes; staging for G4 gives its own.
import java.util.Properties

plugins {
    id("com.android.library") version "{{platform.agp}}"
    id("org.jetbrains.kotlin.android") version "{{platform.kotlin}}"
    `maven-publish`
    signing
}

val release = Properties().apply { file("release.properties").inputStream().use { load(it) } }
group = (findProperty("sherpa.group") as String?) ?: release.getProperty("group")
version = (findProperty("sherpa.version") as String?) ?: release.getProperty("version")

android {
    namespace = "generated.{{ir.package}}.library"
    compileSdk = {{platform.compileSdk}}

    defaultConfig {
        minSdk = {{platform.minSdk}}
        consumerProguardFiles("consumer-rules.pro")
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_{{platform.jvm}}
        targetCompatibility = JavaVersion.VERSION_{{platform.jvm}}
    }

    publishing {
        singleVariant("release") {
            withSourcesJar()
            withJavadocJar()
        }
    }
}

kotlin {
    explicitApi()
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_{{platform.jvm}})
    }
}

// Every module the library ships is published beside it at the library's version, so the POM names each with that version.
dependencies {
{{#each library.exposedModules}}
    api("generated:{{slug}}:$version")
{{/each}}
{{#each library.owned}}
    api("native:{{moduleName}}:$version")
{{/each}}
}

publishing {
    publications {
        register<MavenPublication>("release") {
            artifactId = (findProperty("sherpa.artifact") as String?) ?: release.getProperty("artifact")
            afterEvaluate { from(components["release"]) }
            pom {
                name.set("{{library.name}}")
                description.set("{{app.name}}, delivered by sherpa as a library: make{{app.Module}} is its one wiring entry.")
                licenses { license { name.set("{{librarySettings.pomLicense}}") } }
                scm { url.set("{{librarySettings.pomScm}}") }
            }
        }
    }
    repositories {
        maven {
            name = "sherpa"
            url = uri((findProperty("sherpa.repository") as String?) ?: layout.buildDirectory.dir("m2").get().asFile.path)
        }
    }
}

// Signed only for a release: the key and its passphrase come in the environment, never in a file or an argument.
signing {
    isRequired = findProperty("sherpa.sign") == "true"
    if (isRequired) {
        useInMemoryPgpKeys(System.getenv("SHERPA_SIGNING_KEY"), System.getenv("SHERPA_SIGNING_PASSWORD"))
        sign(publishing.publications)
    }
}
