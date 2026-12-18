import Foundation
import AppRuntime
import LendDomain
import LendReminders
#if canImport(UserNotifications)
import UserNotifications
#endif

/// The reminders of lend.reminders for the app: one local notification at 09:00 on the loan's due
/// date, in the person's time zone, naming the thing and the friend. Reminders may be off: a
/// person who has not allowed notifications gets none, and `schedule` answers false. Under tests
/// the reminders are kept in memory and nothing is asked of the system.
public func makeLendReminders(environment: AppEnvironment) -> any LendRemindersPort {
  if environment.testing {
    return MemoryReminders(book: ReminderBook())
  }
  #if canImport(UserNotifications)
  return NotificationReminders()
  #else
  return MemoryReminders(book: ReminderBook())
  #endif
}

/// The identifier of a loan's reminder.
func reminderID(_ loanId: String) -> String {
  "loan-" + loanId
}

/// The moment of a loan's reminder: 09:00 on its due date in `calendar`.
func reminderDate(of loan: LendDomain.Loan, in calendar: Calendar) -> DateComponents {
  var parts = calendar.dateComponents([.year, .month, .day], from: loan.dueOn)
  parts.hour = 9
  parts.minute = 0
  return parts
}

/// Reminders kept in memory, by loan.
actor ReminderBook {
  private var scheduled: [String: DateComponents] = [:]

  func schedule(_ id: String, at moment: DateComponents) {
    scheduled[id] = moment
  }

  func cancel(_ id: String) {
    scheduled[id] = nil
  }
}

/// Reminders that only remember: every open loan gets one.
struct MemoryReminders: LendRemindersPort {
  let book: ReminderBook

  func schedule(loan: LendDomain.Loan) async throws(LendRemindersError) -> Bool {
    guard loan.status == .lent || loan.status == .due else { return false }
    var utc = Calendar(identifier: .gregorian)
    utc.timeZone = TimeZone(identifier: "UTC") ?? utc.timeZone
    await book.schedule(reminderID(loan.id), at: reminderDate(of: loan, in: utc))
    return true
  }

  func cancel(loanId: String) async throws(LendRemindersError) -> Void {
    await book.cancel(reminderID(loanId))
  }
}

#if canImport(UserNotifications)
/// Reminders as local notifications.
struct NotificationReminders: LendRemindersPort {
  func schedule(loan: LendDomain.Loan) async throws(LendRemindersError) -> Bool {
    guard loan.status == .lent || loan.status == .due else { return false }
    let center = UNUserNotificationCenter.current()
    guard await Self.allowed(center) else { return false }
    let moment = reminderDate(of: loan, in: Calendar.current)
    if let when = Calendar.current.date(from: moment), when <= Date() {
      return false
    }
    let content = UNMutableNotificationContent()
    content.title = loan.thing
    content.body = loan.friend.name
    content.sound = .default
    let trigger = UNCalendarNotificationTrigger(dateMatching: moment, repeats: false)
    let request = UNNotificationRequest(identifier: reminderID(loan.id), content: content, trigger: trigger)
    do {
      try await center.add(request)
    } catch {
      throw LendRemindersError.unavailable
    }
    return true
  }

  func cancel(loanId: String) async throws(LendRemindersError) -> Void {
    let id = reminderID(loanId)
    let center = UNUserNotificationCenter.current()
    center.removePendingNotificationRequests(withIdentifiers: [id])
    center.removeDeliveredNotifications(withIdentifiers: [id])
  }

  /// Whether notifications are allowed, asking the person the first time.
  private static func allowed(_ center: UNUserNotificationCenter) async -> Bool {
    let status = await center.notificationSettings().authorizationStatus
    switch status {
    case .authorized, .provisional:
      return true
    case .notDetermined:
      return (try? await center.requestAuthorization(options: [.alert, .sound])) ?? false
    default:
      return false
    }
  }
}
#endif
