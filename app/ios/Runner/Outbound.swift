import Flutter
import MessageUI
import UIKit

/// Hands work to other apps and system sheets. Nothing is sent or called without the user.
final class Outbound: NSObject, MFMessageComposeViewControllerDelegate, UIDocumentPickerDelegate {
  typealias Reply = (FlutterError?) -> Void

  private var exporting: (file: URL, result: FlutterResult)?

  func openSettings() {
    guard let url = URL(string: UIApplication.openSettingsURLString) else { return }
    UIApplication.shared.open(url)
  }

  func dial(_ number: String, _ done: @escaping Reply) {
    let digits = number.filter { "+*#0123456789".contains($0) }
    let encoded = digits.replacingOccurrences(of: "#", with: "%23")
    guard !digits.isEmpty, let url = URL(string: "tel:\(encoded)") else {
      done(Self.unavailable("This is not a phone number"))
      return
    }
    UIApplication.shared.open(url) { ok in
      done(ok ? nil : Self.unavailable("This device cannot make calls"))
    }
  }

  func sms(to numbers: [String], body: String, _ done: Reply) {
    guard MFMessageComposeViewController.canSendText(), let presenter = Self.topController() else {
      done(Self.unavailable("This device cannot send texts"))
      return
    }
    let composer = MFMessageComposeViewController()
    composer.messageComposeDelegate = self
    composer.recipients = numbers
    composer.body = body
    presenter.present(composer, animated: true)
    done(nil)
  }

  func messageComposeViewController(
    _ controller: MFMessageComposeViewController, didFinishWith result: MessageComposeResult
  ) {
    controller.dismiss(animated: true)
  }

  func share(subject: String, text: String, _ done: Reply) {
    guard let presenter = Self.topController() else {
      done(Self.unavailable("Open Backsight to share"))
      return
    }
    let sheet = UIActivityViewController(
      activityItems: [SharedText(subject: subject, text: text)], applicationActivities: nil)
    // An iPad needs an anchor for the popover.
    if let popover = sheet.popoverPresentationController, let view = presenter.view {
      popover.sourceView = view
      popover.sourceRect = CGRect(x: view.bounds.midX, y: view.bounds.midY, width: 0, height: 0)
      popover.permittedArrowDirections = []
    }
    presenter.present(sheet, animated: true)
    done(nil)
  }

  /// Lets the user pick a place in Files. The temporary copy goes as soon as the picker closes.
  func export(name: String, _ bytes: Data, _ result: @escaping FlutterResult) {
    finishExport(saved: false)
    guard let presenter = Self.topController() else {
      result(Self.unavailable("Open Backsight to export"))
      return
    }
    let file = FileManager.default.temporaryDirectory.appendingPathComponent((name as NSString).lastPathComponent)
    do {
      try bytes.write(to: file, options: [.atomic, .completeFileProtection])
    } catch {
      result(Self.unavailable("The file could not be written"))
      return
    }
    exporting = (file, result)
    let picker = UIDocumentPickerViewController(forExporting: [file], asCopy: true)
    picker.delegate = self
    presenter.present(picker, animated: true)
  }

  func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
    finishExport(saved: true)
  }

  func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
    finishExport(saved: false)
  }

  private func finishExport(saved: Bool) {
    guard let current = exporting else { return }
    exporting = nil
    try? FileManager.default.removeItem(at: current.file)
    current.result(saved)
  }

  private static func unavailable(_ message: String) -> FlutterError {
    FlutterError(code: "unavailable", message: message, details: nil)
  }

  private static func topController() -> UIViewController? {
    let windows = UIApplication.shared.connectedScenes
      .compactMap { $0 as? UIWindowScene }
      .flatMap { $0.windows }
    var top = (windows.first { $0.isKeyWindow } ?? windows.first)?.rootViewController
    while let next = top?.presentedViewController, !next.isBeingDismissed { top = next }
    return top
  }
}

private final class SharedText: NSObject, UIActivityItemSource {
  private let subject: String
  private let text: String

  init(subject: String, text: String) {
    self.subject = subject
    self.text = text
  }

  func activityViewControllerPlaceholderItem(_ activityViewController: UIActivityViewController) -> Any { text }

  func activityViewController(
    _ activityViewController: UIActivityViewController, itemForActivityType activityType: UIActivity.ActivityType?
  ) -> Any? { text }

  func activityViewController(
    _ activityViewController: UIActivityViewController,
    subjectForActivityType activityType: UIActivity.ActivityType?
  ) -> String { subject }
}
