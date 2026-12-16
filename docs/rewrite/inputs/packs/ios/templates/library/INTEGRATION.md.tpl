# Using {{library.name}} in your app

Written by sherpa from the IR of {{app.app}} {{app.version}}. Never edited by hand: what it says is what G4's consumer app proves.

## Add the library

{{#if is.libraryForm.spm}}
Add the Swift package `{{library.name}}` to your app (File > Add Package Dependencies), and link its one product, `{{library.name}}`, to your app's target. It needs iOS {{platform.ios}} or later.
{{/if}}
{{#if is.libraryForm.xcframework}}
Add `{{library.name}}.xcframework` and the frameworks beside it to your app's target (Frameworks, Libraries, and Embedded Content: Embed & Sign). They need iOS {{platform.ios}} or later.
{{/if}}

## Wire it

```swift
import {{library.name}}

let root = make{{app.Module}}(SherpaEnvironment(files: URL.applicationSupportDirectory, request: { capability in /* ask the person */ false }))
// On screen: {{app.Module}}RootView(root: root)
```

`make{{app.Module}}` makes every port with the module the library ships:

| Port | Made by | Yours to override |
|---|---|---|
{{#each library.ports}}
| `{{Port}}` | {{#if module}}`{{factory}}(environment:)`{{else}}`Default{{Port}}()`{{/if}} | `overrides: .init({{as}}: yours)` |
{{/each}}

An implementation of your own passes the port's contract: `{{library.override.Port}}Contract.observe { yours }` runs every case the library's IR defines and gives one line per call, which sherpa checks.

## What your app declares

{{#if app.capabilities}}
The library asks the person for these capabilities. Your app's Info.plist carries each usage description: include `Sherpa-InfoPlist.xcconfig` in your target's build settings, with `GENERATE_INFOPLIST_FILE = YES`, or copy the keys.

| Capability | Key | Purpose |
|---|---|---|
{{#each library.purposes}}
| {{capability}} | `{{key}}` | {{language}}: {{text}} |
{{/each}}
{{else}}
The library asks the person for no capability: your app declares no usage description for it.
{{/if}}

{{#if app.hasPrivacyData}}
Data the library collects, as your app's privacy report shows it (the library's privacy manifest comes with it):

{{#each app.privacyData}}
- `{{category}}`{{#if linked}}, linked to the person{{/if}}{{#if tracking}}, used to track{{/if}}
{{/each}}
{{else}}
The library collects no data that leaves the device. Its privacy manifest comes with it and says so.
{{/if}}

{{#if app.background}}
Background modes your app's Info.plist lists under `UIBackgroundModes`: {{#each app.background sep=", "}}`{{mode}}`{{/each}}.
{{/if}}

A capability is asked for at run time by the module that needs it, through `SherpaEnvironment.request`, by its neutral name.
