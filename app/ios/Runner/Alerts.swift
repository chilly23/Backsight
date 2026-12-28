import UIKit
import UserNotifications

final class Alerts: NSObject, UNUserNotificationCenterDelegate {
  private static let category = "alert"
  private static let stoppedId = "protection-stopped"
  private static let prefix = "alert."

  /// Set once the engine is up. A tap that came earlier is handed over then.
  var onOpened: ((String) -> Void)? {
    didSet {
      guard let id = early, let onOpened = onOpened else { return }
      early = nil
      onOpened(id)
    }
  }

  private let center = UNUserNotificationCenter.current()
  private var early: String?

  func register() {
    center.delegate = self
    // Shown in place of the details when previews are hidden on the lock screen.
    center.setNotificationCategories([
      UNNotificationCategory(
        identifier: Self.category, actions: [], intentIdentifiers: [],
        hiddenPreviewsBodyPlaceholder: "Open Backsight", options: [])
    ])
  }

  func access(_ done: @escaping (Access) -> Void) {
    center.getNotificationSettings { settings in
      let access: Access
      switch settings.authorizationStatus {
      case .notDetermined: access = .denied
      case .denied: access = .blocked
      default: access = .granted
      }
      DispatchQueue.main.async { done(access) }
    }
  }

  func requestAccess(_ done: @escaping () -> Void) {
    center.requestAuthorization(options: [.alert, .sound]) { _, _ in
      DispatchQueue.main.async(execute: done)
    }
  }

  func show(id: String, title: String, body: String) {
    let content = UNMutableNotificationContent()
    content.title = title
    content.body = body
    content.sound = .default
    content.categoryIdentifier = Self.category
    center.add(UNNotificationRequest(identifier: Self.prefix + id, content: content, trigger: nil))
  }

  func cancel(id: String) {
    center.removeDeliveredNotifications(withIdentifiers: [Self.prefix + id])
    center.removePendingNotificationRequests(withIdentifiers: [Self.prefix + id])
  }

  func cancelAll() {
    center.removeAllDeliveredNotifications()
    center.removeAllPendingNotificationRequests()
  }

  /// Called while the app is being closed, so it waits briefly for the system to take it.
  func protectionStopped() {
    let content = UNMutableNotificationContent()
    content.title = "Protection stopped"
    content.body = "Open Backsight to turn it on again"
    content.categoryIdentifier = Self.category
    let handedOver = DispatchSemaphore(value: 0)
    center.add(UNNotificationRequest(identifier: Self.stoppedId, content: content, trigger: nil)) { _ in
      handedOver.signal()
    }
    _ = handedOver.wait(timeout: .now() + 1)
  }

  func userNotificationCenter(
    _ center: UNUserNotificationCenter, willPresent notification: UNNotification,
    withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void
  ) {
    completionHandler([.banner, .list, .sound])
  }

  func userNotificationCenter(
    _ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
    withCompletionHandler completionHandler: @escaping () -> Void
  ) {
    let id = response.notification.request.identifier
    let wasTapped = response.actionIdentifier == UNNotificationDefaultActionIdentifier
    DispatchQueue.main.async { [weak self] in
      if wasTapped && id.hasPrefix(Self.prefix) { self?.opened(String(id.dropFirst(Self.prefix.count))) }
      completionHandler()
    }
  }

  private func opened(_ id: String) {
    if let onOpened = onOpened {
      onOpened(id)
    } else {
      early = id
    }
  }
}
