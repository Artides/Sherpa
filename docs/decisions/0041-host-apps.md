# 0041 The app that hosts the generated code is written by people

2026-12-11 · closing pass · closes the question of runnable apps

> **Superseded by 0144 and 0145 (M16, 0140 q1).** The engine writes the app: each module people own exports one factory, the generated entry `make{App}(environment)` makes every module, and the team is linked in a signed release record (0142). The host apps of the samples are deleted.

**Context.** The composition root sherpa generates takes the modules people own as arguments (0028). Something must create those modules, and that needs what only the platform project knows: a context, a directory, an entitlement.

**Decision.** The host app is L4: people write it, sherpa never does. It is a few lines that make the modules people own and hand them to the generated root. The sample has both: `examples/notes/app/ios` (an Xcode project with one Swift file, depending on the generated package and on the store's package) and `examples/notes/app/android` (a Gradle application with one activity, including the generated project and the store as builds).

**Rejected.** Generating the Xcode project from a template: its format is not a contract a template can keep across Xcode versions, and a signing team is nobody's to guess. Generating the Android activity: it would have to know the constructor of every module people own.

**What running them showed.** Both build and start, and on the Android emulator a note was created through the real store and listed. With the keyboard open the Save and Cancel actions of the editor were out of reach, because the generated screen did not scroll: no vector can see that. The Compose pack now tells the implementer that a screen scrolls and is padded for the keyboard, with a checklist statement for the verifier (AND-S8), and the views were generated again.

**Limits.** The hosts are outside every gate: nothing checks that a host hands the root the right module. On iOS the app was launched and its first screen seen; no flow was driven there, because the simulator has no input from a command line.
