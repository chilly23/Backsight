import UIKit

/// Hides the app in the app switcher and behind system panels.
final class PrivacyCover {
  var isEnabled = false {
    didSet { if !isEnabled { remove() } }
  }

  private var covers: [UIView] = []
  private var observers: [NSObjectProtocol] = []

  init() {
    let center = NotificationCenter.default
    observers = [
      center.addObserver(forName: UIScene.willDeactivateNotification, object: nil, queue: nil) { [weak self] note in
        self?.add(to: note.object as? UIWindowScene)
      },
      center.addObserver(forName: UIScene.didActivateNotification, object: nil, queue: nil) { [weak self] _ in
        self?.remove()
      },
    ]
  }

  deinit {
    observers.forEach { NotificationCenter.default.removeObserver($0) }
  }

  private func add(to scene: UIWindowScene?) {
    guard isEnabled, covers.isEmpty, let scene = scene else { return }
    for window in scene.windows {
      let cover = UIView(frame: window.bounds)
      cover.autoresizingMask = [.flexibleWidth, .flexibleHeight]
      cover.backgroundColor = UIColor(named: "Splash") ?? .systemBackground
      window.addSubview(cover)
      covers.append(cover)
    }
  }

  private func remove() {
    covers.forEach { $0.removeFromSuperview() }
    covers.removeAll()
  }
}
