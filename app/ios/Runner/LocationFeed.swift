import CoreLocation

/// Position every fifteen seconds or twenty metres. The running updates are also what keeps the
/// app, and so the detection, alive in the background while protection is on.
final class LocationFeed: NSObject, CLLocationManagerDelegate {
  private static let interval: TimeInterval = 15
  private static let minInterval: TimeInterval = 5
  private static let distance: CLLocationDistance = 20
  private static let staleAfter: TimeInterval = 60

  var onStateChange: (() -> Void)?

  private let events: Events
  private let manager = CLLocationManager()
  private var last: CLLocation?
  private var waitingForAccess: (() -> Void)?

  init(events: Events) {
    self.events = events
    super.init()
    manager.delegate = self
    manager.desiredAccuracy = kCLLocationAccuracyNearestTenMeters
    manager.distanceFilter = kCLDistanceFilterNone
    manager.activityType = .other
    manager.pausesLocationUpdatesAutomatically = false
  }

  /// Approximate location is a few kilometres wide, useless here, but iOS will ask again for it.
  var access: Access {
    switch manager.authorizationStatus {
    case .authorizedAlways, .authorizedWhenInUse:
      return manager.accuracyAuthorization == .fullAccuracy ? .granted : .denied
    case .notDetermined: return .denied
    case .denied, .restricted: return .blocked
    @unknown default: return .blocked
    }
  }

  func requestAccess(_ done: @escaping () -> Void) {
    guard manager.authorizationStatus == .notDetermined else {
      requestPrecise(done)
      return
    }
    let previous = waitingForAccess
    waitingForAccess = { [weak self] in
      previous?()
      self?.requestPrecise(done)
    }
    manager.requestWhenInUseAuthorization()
  }

  private func requestPrecise(_ done: @escaping () -> Void) {
    let status = manager.authorizationStatus
    let isAllowed = status == .authorizedWhenInUse || status == .authorizedAlways
    guard isAllowed, manager.accuracyAuthorization == .reducedAccuracy else {
      done()
      return
    }
    manager.requestTemporaryFullAccuracyAuthorization(withPurposeKey: "Watching") { _ in
      DispatchQueue.main.async(execute: done)
    }
  }

  /// The system call can block, so it stays off the main thread.
  func readEnabled(_ done: @escaping (Bool) -> Void) {
    DispatchQueue.global(qos: .userInitiated).async {
      let isOn = CLLocationManager.locationServicesEnabled()
      DispatchQueue.main.async { done(isOn) }
    }
  }

  func start() {
    last = nil
    manager.allowsBackgroundLocationUpdates = true
    manager.showsBackgroundLocationIndicator = true
    manager.startUpdatingLocation()
  }

  func stop() {
    manager.stopUpdatingLocation()
    manager.allowsBackgroundLocationUpdates = false
  }

  func locationManagerDidChangeAuthorization(_ manager: CLLocationManager) {
    if manager.authorizationStatus != .notDetermined, let done = waitingForAccess {
      waitingForAccess = nil
      done()
    }
    onStateChange?()
  }

  func locationManager(_ manager: CLLocationManager, didUpdateLocations locations: [CLLocation]) {
    guard let fix = locations.last, fix.horizontalAccuracy >= 0,
      -fix.timestamp.timeIntervalSinceNow < Self.staleAfter
    else { return }
    if let last = last {
      let elapsed = fix.timestamp.timeIntervalSince(last.timestamp)
      let hasMoved = fix.distance(from: last) >= Self.distance
      guard elapsed >= Self.interval || (hasMoved && elapsed >= Self.minInterval) else { return }
    }
    last = fix
    events.emit(
      "fix",
      [
        "t": Events.now,
        "lat": fix.coordinate.latitude,
        "lon": fix.coordinate.longitude,
        "acc": fix.horizontalAccuracy,
        "speed": max(0, fix.speed),
      ])
  }

  // Required by the delegate. Core Location keeps trying by itself after an error.
  func locationManager(_ manager: CLLocationManager, didFailWithError error: Error) {}
}
