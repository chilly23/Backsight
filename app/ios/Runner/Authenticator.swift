import LocalAuthentication

/// Face, fingerprint or passcode, through the system's own screen.
final class Authenticator {
  private var current: LAContext?

  var isAvailable: Bool { LAContext().canEvaluatePolicy(.deviceOwnerAuthentication, error: nil) }

  func authenticate(reason: String, _ done: @escaping (Bool) -> Void) {
    current?.invalidate()
    let context = LAContext()
    guard !reason.isEmpty, context.canEvaluatePolicy(.deviceOwnerAuthentication, error: nil) else {
      done(false)
      return
    }
    current = context
    context.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: reason) { ok, _ in
      DispatchQueue.main.async { done(ok) }
    }
  }
}
