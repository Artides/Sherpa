import Foundation
import NotesNoteStore
import XCTest

@testable import NoteStore

/// Runs the calls sherpa generated from the port IR and prints what the store did.
/// `sherpa gate run G3 notes.note-store --target ios` reads the lines and checks the postconditions of the IR.
final class ContractTests: XCTestCase {
  func test_contract() async throws {
    let lines = await NoteStoreContract.observe {
      JSONFileNoteStore(directory: FileManager.default.temporaryDirectory.appending(path: UUID().uuidString))
    }
    XCTAssertFalse(lines.isEmpty)
    for line in lines { print(line) }
  }
}
