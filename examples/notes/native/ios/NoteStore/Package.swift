// swift-tools-version: 6.0
// Owned by notes-platform-team. People write this module; sherpa never does.
// It compiles against the interface sherpa generates from the port IR notes.note-store.
import PackageDescription

let package = Package(
  name: "NoteStore",
  platforms: [.iOS(.v17)],
  products: [.library(name: "NoteStore", targets: ["NoteStore"])],
  dependencies: [.package(name: "SherpaGenerated", path: "../../../generated/ios")],
  targets: [
    .target(
      name: "NoteStore",
      dependencies: [
        .product(name: "NotesDomain", package: "SherpaGenerated"),
        .product(name: "NotesNoteStore", package: "SherpaGenerated"),
      ]),
    .testTarget(name: "NoteStoreTests", dependencies: ["NoteStore"]),
  ]
)
