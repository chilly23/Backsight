import CoreBluetooth
import UIKit

/// Listens to Bluetooth LE advertisements and never connects to anything.
///
/// In the background iOS only reports devices that advertise a service the app names, so a list of
/// tracker and phone services takes over then. Everything else is unseen until the app is opened.
final class BleScanner: NSObject, CBCentralManagerDelegate {
  private static let batchInterval: TimeInterval = 2
  private static let maxPerBatch = 1000
  private static let maxName = 64
  private static let backgroundServices = [
    "FD5A", "FD59",  // Samsung SmartTag
    "FEED", "FEEC",  // Tile
    "FEAA",  // Google Find Hub
    "FCB2",  // Unwanted tracker standard
    "FE2C", "FEF3", "FCF1", "FE9F",  // Google
    "FD6F",  // Exposure notification
    "FE33",  // Chipolo
  ].map { CBUUID(string: $0) }

  var onStateChange: (() -> Void)?

  private let events: Events
  private var central: CBCentralManager?
  private var wanted = false
  private var batch: [String: [String: Any]] = [:]
  private var timer: Timer?
  private var waitingForAccess: (() -> Void)?
  private var waitingForPower: [(Bool) -> Void] = []

  init(events: Events) {
    self.events = events
    super.init()
    let center = NotificationCenter.default
    center.addObserver(
      self, selector: #selector(rescan), name: UIApplication.didEnterBackgroundNotification, object: nil)
    center.addObserver(
      self, selector: #selector(rescan), name: UIApplication.didBecomeActiveNotification, object: nil)
  }

  var access: Access {
    switch CBManager.authorization {
    case .allowedAlways: return .granted
    case .notDetermined: return .denied
    case .denied, .restricted: return .blocked
    @unknown default: return .blocked
    }
  }

  /// Creating the manager is what makes iOS ask.
  func requestAccess(_ done: @escaping () -> Void) {
    guard CBManager.authorization == .notDetermined else {
      done()
      return
    }
    let previous = waitingForAccess
    waitingForAccess = {
      previous?()
      done()
    }
    ensureCentral()
  }

  /// The state is unknown for a moment after the manager is created.
  func readPower(_ done: @escaping (Bool) -> Void) {
    guard access == .granted else {
      done(false)
      return
    }
    let state = ensureCentral().state
    if state != .unknown && state != .resetting {
      done(state == .poweredOn)
      return
    }
    waitingForPower.append(done)
    DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [weak self] in self?.answerPower() }
  }

  func start() {
    wanted = true
    ensureCentral()
    rescan()
    let timer = Timer(timeInterval: Self.batchInterval, repeats: true) { [weak self] _ in self?.flush() }
    RunLoop.main.add(timer, forMode: .common)
    self.timer = timer
  }

  func stop() {
    wanted = false
    timer?.invalidate()
    timer = nil
    if let central = central, central.state == .poweredOn { central.stopScan() }
    flush()
  }

  @discardableResult
  private func ensureCentral() -> CBCentralManager {
    if let central = central { return central }
    let created = CBCentralManager(
      delegate: self, queue: .main, options: [CBCentralManagerOptionShowPowerAlertKey: false])
    central = created
    return created
  }

  @objc private func rescan() {
    guard wanted, let central = central, central.state == .poweredOn else { return }
    central.stopScan()
    let inBackground = UIApplication.shared.applicationState == .background
    central.scanForPeripherals(
      withServices: inBackground ? Self.backgroundServices : nil,
      options: [CBCentralManagerScanOptionAllowDuplicatesKey: true])
  }

  func centralManagerDidUpdateState(_ central: CBCentralManager) {
    if CBManager.authorization != .notDetermined, let done = waitingForAccess {
      waitingForAccess = nil
      done()
    }
    if central.state != .unknown && central.state != .resetting { answerPower() }
    rescan()
    onStateChange?()
  }

  private func answerPower() {
    let waiting = waitingForPower
    waitingForPower.removeAll()
    let isOn = central?.state == .poweredOn
    waiting.forEach { $0(isOn) }
  }

  func centralManager(
    _ central: CBCentralManager, didDiscover peripheral: CBPeripheral,
    advertisementData: [String: Any], rssi RSSI: NSNumber
  ) {
    let rssi = RSSI.intValue
    // 127 means that no reading was available.
    guard rssi < 20 else { return }
    let id = peripheral.identifier.uuidString.lowercased()
    guard let known = batch[id] else {
      if batch.count < Self.maxPerBatch {
        batch[id] = describe(id: id, name: peripheral.name, advertisementData, rssi: rssi)
      }
      return
    }
    let fresh = describe(id: id, name: peripheral.name, advertisementData, rssi: rssi)
    let isStronger = rssi > (known["rssi"] as? Int ?? Int.min)
    batch[id] = isStronger ? fill(fresh, from: known) : fill(known, from: fresh)
  }

  /// Devices rotate through several advertisements; keep the strongest and fill its gaps.
  private func fill(_ main: [String: Any], from other: [String: Any]) -> [String: Any] {
    var merged = main.merging(other) { mine, _ in mine }
    // Company and payload belong together.
    if main["company"] != nil { merged["mfr"] = main["mfr"] }
    var services = main["services"] as? [String] ?? []
    for service in other["services"] as? [String] ?? [] where !services.contains(service) {
      services.append(service)
    }
    merged["services"] = services
    let mine = main["serviceData"] as? [String: String] ?? [:]
    merged["serviceData"] = mine.merging(other["serviceData"] as? [String: String] ?? [:]) { first, _ in first }
    return merged
  }

  private func describe(id: String, name: String?, _ data: [String: Any], rssi: Int) -> [String: Any] {
    let services = data[CBAdvertisementDataServiceUUIDsKey] as? [CBUUID] ?? []
    let serviceData = data[CBAdvertisementDataServiceDataKey] as? [CBUUID: Data] ?? [:]
    var item: [String: Any] = [
      "id": id,
      "rssi": rssi,
      "services": services.map { $0.uuidString.lowercased() },
      "serviceData": Dictionary(
        serviceData.map { ($0.key.uuidString.lowercased(), $0.value.hex) }, uniquingKeysWith: { first, _ in first }),
      "addrType": "unknown",
      "connectable": (data[CBAdvertisementDataIsConnectable] as? NSNumber)?.boolValue ?? false,
    ]
    if let name = clean(data[CBAdvertisementDataLocalNameKey] as? String ?? name) { item["name"] = name }
    if let tx = data[CBAdvertisementDataTxPowerLevelKey] as? NSNumber { item["tx"] = tx.intValue }
    if let maker = data[CBAdvertisementDataManufacturerDataKey] as? Data, maker.count >= 2 {
      let bytes = [UInt8](maker)
      item["company"] = Int(bytes[0]) | Int(bytes[1]) << 8
      item["mfr"] = Data(bytes.dropFirst(2)).hex
    }
    return item
  }

  /// Names are chosen by strangers: drop control and direction-changing characters.
  private func clean(_ name: String?) -> String? {
    guard let name = name else { return nil }
    let kept = name.unicodeScalars.filter {
      $0.properties.generalCategory != .control && $0.properties.generalCategory != .format
    }
    let text = String(String.UnicodeScalarView(kept)).trimmingCharacters(in: .whitespacesAndNewlines)
    return text.isEmpty ? nil : String(text.prefix(Self.maxName))
  }

  private func flush() {
    guard !batch.isEmpty else { return }
    let items = Array(batch.values)
    batch.removeAll()
    events.emit("ble", ["t": Events.now, "items": items])
  }
}

private extension Data {
  var hex: String { map { String(format: "%02x", $0) }.joined() }
}
