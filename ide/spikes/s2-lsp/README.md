# S2 probe: a language server driven over stdio

`probe.py` starts a server, opens one file, asks for completion (until the expected names appear), hover, definition and
diagnostics, and prints the timings and the memory of the server's process tree. Report: `docs/ide/reports/S2.md`.

```sh
export S2=$(mktemp -d) SIM_SDK=$(xcrun --sdk iphonesimulator --show-sdk-path)
mkdir -p $S2/proj/generated $S2/proj/native/ios
cp -R examples/notes/generated/ios $S2/proj/generated/ios
cp -R examples/notes/native/ios/NoteStore $S2/proj/native/ios/
python3 ide/spikes/s2-lsp/probe.py ide/spikes/s2-lsp/gen.json   # generated package
python3 ide/spikes/s2-lsp/probe.py ide/spikes/s2-lsp/nat.json   # native module
```

Run each twice: the first run is cold (the build cache under `$S2/cache` is empty), the second warm. Nothing is written
into the copied project.
