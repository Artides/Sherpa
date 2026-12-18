import Foundation
import AppRuntime
import LendContacts
#if canImport(UIKit) && canImport(ContactsUI)
import Contacts
import ContactsUI
import UIKit
#endif

/// The contacts of lend.contacts for the app: the system's contact picker, which runs outside the
/// app and needs no access to the address book; only the name and the contact's opaque identifier
/// come back. Under tests it picks one fixed contact without showing anything.
public func makeLendContacts(environment: AppEnvironment) -> any LendContactsPort {
  environment.testing ? FixedContacts() : SystemContacts()
}

/// One contact, always the same.
struct FixedContacts: LendContactsPort {
  func pick() async throws(LendContactsError) -> LendContacts.Picked {
    LendContacts.Picked(name: "Ada Lovelace", reference: "contact-1")
  }
}

/// The system's contact picker.
struct SystemContacts: LendContactsPort {
  func pick() async throws(LendContactsError) -> LendContacts.Picked {
    #if canImport(UIKit) && canImport(ContactsUI)
    let result = await PickerSession.run()
    return try result.get()
    #else
    throw LendContactsError.cancelled
    #endif
  }
}

#if canImport(UIKit) && canImport(ContactsUI)
/// One showing of the picker, kept alive until the person picks or closes it.
@MainActor
final class PickerSession: NSObject {
  private var continuation: CheckedContinuation<Result<LendContacts.Picked, LendContactsError>, Never>?
  private var keptAlive: PickerSession?

  /// Shows the picker over the screen on top and gives what the person did.
  static func run() async -> Result<LendContacts.Picked, LendContactsError> {
    let session = PickerSession()
    return await session.present()
  }

  private func present() async -> Result<LendContacts.Picked, LendContactsError> {
    await withCheckedContinuation { continuation in
      self.continuation = continuation
      guard let top = Self.topController() else {
        finish(.failure(.cancelled))
        return
      }
      let picker = CNContactPickerViewController()
      picker.delegate = self
      keptAlive = self
      top.present(picker, animated: true)
    }
  }

  private func finish(_ result: Result<LendContacts.Picked, LendContactsError>) {
    continuation?.resume(returning: result)
    continuation = nil
    keptAlive = nil
  }

  private static func topController() -> UIViewController? {
    let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
    let scene = scenes.first { $0.activationState == .foregroundActive } ?? scenes.first
    var top = scene?.keyWindow?.rootViewController
    while let presented = top?.presentedViewController {
      top = presented
    }
    return top
  }
}

extension PickerSession: @preconcurrency CNContactPickerDelegate {
  func contactPicker(_ picker: CNContactPickerViewController, didSelect contact: CNContact) {
    let formatted = CNContactFormatter.string(from: contact, style: .fullName) ?? ""
    let name = formatted.isEmpty ? contact.organizationName : formatted
    finish(.success(LendContacts.Picked(name: name, reference: contact.identifier)))
  }

  func contactPickerDidCancel(_ picker: CNContactPickerViewController) {
    finish(.failure(.cancelled))
  }
}
#endif
