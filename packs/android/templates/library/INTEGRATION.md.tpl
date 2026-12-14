# Using {{library.name}} in your app

Written by sherpa from the IR of {{app.app}} {{app.version}}. Never edited by hand: what it says is what G4's consumer app proves.

## Add the library

Add the Maven repository the library is published to, and the dependency, to your app's module:

```kotlin
dependencies {
    implementation("<group>:<artifact>:<version>")
}
```

The coordinates and the version are those of the library's release (`sherpa release show`). It needs minSdk {{platform.minSdk}} or later and Kotlin {{platform.kotlin}}.

## Wire it

```kotlin
import generated.{{ir.package}}.library.SherpaEnvironment
import generated.{{ir.package}}.library.make{{app.Module}}

val root = make{{app.Module}}(SherpaEnvironment(filesDir, ::request, applicationContext))
// On screen: {{app.Module}}RootView(root = root)
```

`make{{app.Module}}` makes every port with the module the library ships:

| Port | Made by | Yours to override |
|---|---|---|
{{#each library.ports}}
| `{{Port}}` | {{#if module}}`{{moduleName}}.{{factory}}(environment)`{{else}}`Default{{Port}}()`{{/if}} | `overrides = {{app.Module}}Overrides({{as}} = yours)` |
{{/each}}

An implementation of your own passes the port's contract: `{{library.override.Port}}Contract.observe { yours }` runs every case the library's IR defines and gives one line per call, which sherpa checks.

## What your app declares

{{#if app.capabilities}}
The library's manifest declares the permissions its ports need, and your app's manifest merge brings them in:

| Capability | Permission | Purpose |
|---|---|---|
{{#each library.purposes}}
| {{capability}} | `{{key}}` | {{language}}: {{text}} |
{{/each}}

Ask for them at run time with the Activity Result API before the library needs them: `SherpaEnvironment.request` receives the capability's neutral name.
{{else}}
The library needs no permission: its manifest declares none, and your app asks the person for nothing on its behalf.
{{/if}}

{{#if app.hasPrivacyData}}
Data the library collects, for your app's data safety form in Google Play:

{{#each app.privacyData}}
- `{{category}}`{{#if linked}}, linked to the person{{/if}}{{#if tracking}}, used to track{{/if}}
{{/each}}
{{else}}
The library collects no data that leaves the device.
{{/if}}
