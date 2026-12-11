# 0025 The Jetpack Compose pack

2026-12-11 · proposed at M3 · the developer chose ViewModel + StateFlow, minSdk 26, tests on the JVM

- **Project.** `generated/android` is one Gradle build with a module per IR: a domain and a port are Kotlin/JVM libraries, a feature is an Android library with Compose. Kotlin 2.0.21, AGP 8.9.1, Gradle 8.11.1, compileSdk 35, minSdk 26.
- **No Gradle wrapper.** A wrapper needs a binary jar, which a template cannot write. The project's configuration names the Gradle program (`adapters.android.gradle`) and the SDK (`adapters.android.sdk`).
- **Errors are values.** A port operation returns `<Port>Result<T>` (`Ok` or `Failed` with an entry of the port's error enum), a use case `<Feature>Result<T>`. Kotlin has no typed throws, so nothing throws: the compiler makes every caller handle both cases, which is what typed throws do on iOS. A code rule forbids `throw` and `catch` in what models write.
- **State holder.** `class <Screen>ViewModel : ViewModel()` exposing one `StateFlow<<Screen>State>`. The state is a data class written by a template: phase, fields, derived values and the sets of visible and enabled nodes. `start()` and `send(event)` are `suspend` and run to the end in the caller's coroutine, without `viewModelScope`: that is what lets a test replay a scenario step by step.
- **Navigation.** The flow keeps the stack of open screens in a `StateFlow`; it is the one source of truth and what the tests drive. `<Feature>FlowView` shows it with Navigation Compose: one destination per position in the stack, and the controller is moved to follow the stack, never the other way. The system's back gesture is not a route of the IR and moves nothing. The view compiles and has never run on a device.
- **Tests on the JVM.** JUnit 4 with kotlinx-coroutines-test, run by Gradle on the machine: no emulator. They replay the vectors against the flow and the state holders. A Composable is compiled and read by the verifier; it is never run.
- **Texts.** One `strings.xml` per language of the catalog (`values`, `values-it`); views use `stringResource(R.string.<key>)`.
- **Lint and format.** ktlint 1.5.0 through a Gradle task of the generated project.
- **The module people own.** `native/android/notestore` is its own Gradle build that includes the generated one as source; its contract test prints the observations the engine checks.
