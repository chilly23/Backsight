import Flutter
import UIKit

/// The contract in docs/CONTRACT.md. Every call and reply is on the main thread.
final class NativeBridge: NSObject {
  private let methods: FlutterMethodChannel
  private let eventChannel: FlutterEventChannel
  private let events = Events()
  private let alerts: Alerts
  private let ble: BleScanner
  private let location: LocationFeed
  private let siren = Siren()
  private let vault = Vault()
  private let vaultQueue = DispatchQueue(label: "app.backsight.mobile.vault", qos: .userInitiated)
  private let authenticator = Authenticator()
  private let outbound = Outbound()
  private let cover = PrivacyCover()
  private var running = false
  private var openedAlert: String?

  init(messenger: FlutterBinaryMessenger, alerts: Alerts) {
    methods = FlutterMethodChannel(name: "backsight/native", binaryMessenger: messenger)
    eventChannel = FlutterEventChannel(name: "backsight/events", binaryMessenger: messenger)
    self.alerts = alerts
    ble = BleScanner(events: events)
    location = LocationFeed(events: events)
    super.init()

    eventChannel.setStreamHandler(events)
    methods.setMethodCallHandler { [weak self] call, result in
      guard let self = self else {
        result(FlutterMethodNotImplemented)
        return
      }
      self.handle(call, result)
    }
    ble.onStateChange = { [weak self] in self?.emitState() }
    location.onStateChange = { [weak self] in self?.emitState() }
    alerts.onOpened = { [weak self] id in self?.opened(id) }
    NotificationCenter.default.addObserver(
      self, selector: #selector(willTerminate), name: UIApplication.willTerminateNotification, object: nil)
  }

  private func handle(_ call: FlutterMethodCall, _ result: @escaping FlutterResult) {
    let arguments = Arguments(call.arguments)
    do {
      switch call.method {
      case "info":
        result(info())
      case "permissions":
        permissions(result)
      case "requestPermissions":
        location.requestAccess { [weak self] in
          self?.ble.requestAccess {
            self?.alerts.requestAccess {
              self?.permissions(result)
            }
          }
        }
      case "radios":
        radios { result($0) }
      case "openSettings":
        // iOS only lets an app open its own page.
        outbound.openSettings()
        result(nil)

      case "start":
        start(result)
      case "stop":
        stop()
        result(nil)
      case "isRunning":
        result(running)
      case "setStatus":
        // iOS has no ongoing notification; the location indicator shows that the app is active.
        result(nil)

      case "alert":
        alerts.show(
          id: try arguments.string("id"), title: try arguments.string("title"), body: try arguments.string("body"))
        result(nil)
      case "cancelAlert":
        alerts.cancel(id: try arguments.string("id"))
        result(nil)
      case "siren":
        if try arguments.bool("on") {
          try siren.start()
        } else {
          siren.stop()
        }
        result(nil)

      case "dial":
        outbound.dial(try arguments.string("number")) { result($0) }
      case "sms":
        outbound.sms(to: try arguments.strings("numbers"), body: try arguments.string("body")) { result($0) }
      case "share":
        outbound.share(subject: try arguments.string("subject"), text: try arguments.string("text")) { result($0) }

      case "exportFile":
        outbound.export(name: try arguments.string("name"), try arguments.bytes("bytes"), result)

      case "wifiInfo":
        WifiInfoReader.read { result($0) }

      case "loadVault":
        onVault(result) { vault in
          guard let bytes = try vault.load() else { return nil }
          return FlutterStandardTypedData(bytes: bytes)
        }
      case "saveVault":
        let bytes = try arguments.bytes("bytes")
        onVault(result) {
          try $0.save(bytes)
          return nil
        }
      case "wipeVault":
        alerts.cancelAll()
        onVault(result) {
          try $0.wipe()
          return nil
        }

      case "authenticate":
        authenticator.authenticate(reason: try arguments.string("reason")) { result($0) }
      case "canAuthenticate":
        result(authenticator.isAvailable)
      case "secureScreen":
        cover.isEnabled = try arguments.bool("on")
        result(nil)
      case "takeOpened":
        result(openedAlert)
        openedAlert = nil

      default:
        result(FlutterMethodNotImplemented)
      }
    } catch let error as Arguments.Missing {
      result(FlutterError(code: "argument", message: "\(error.key) is missing", details: nil))
    } catch {
      result(FlutterError(code: "failed", message: error.localizedDescription, details: nil))
    }
  }

  private func info() -> [String: Any] {
    let region: String?
    if #available(iOS 16, *) {
      region = Locale.current.region?.identifier
    } else {
      region = Locale.current.regionCode
    }
    // A region can also be a number such as 419 for Latin America.
    let country = region.flatMap { $0.count == 2 ? $0.uppercased() : nil } ?? ""
    return [
      "platform": "ios",
      "sdk": ProcessInfo.processInfo.operatingSystemVersion.majorVersion,
      "version": Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "",
      "country": country,
      "wifiScan": false,
    ]
  }

  private func permissions(_ result: @escaping FlutterResult) {
    alerts.access { [weak self] notifications in
      guard let self = self else { return }
      result([
        "location": self.location.access.rawValue,
        "nearby": self.ble.access.rawValue,
        "notifications": notifications.rawValue,
      ])
    }
  }

  private func radios(_ done: @escaping ([String: Any]) -> Void) {
    ble.readPower { [weak self] bluetooth in
      self?.location.readEnabled { location in
        done(["bluetooth": bluetooth, "wifi": WifiInfoReader.hasAddress, "location": location])
      }
    }
  }

  private func start(_ result: @escaping FlutterResult) {
    if location.access != .granted {
      result(["ok": false, "error": "Allow precise location first"])
      return
    }
    if ble.access != .granted {
      result(["ok": false, "error": "Allow Bluetooth first"])
      return
    }
    if !running {
      running = true
      location.start()
      ble.start()
      emitState()
    }
    result(["ok": true])
  }

  private func stop() {
    guard running else { return }
    running = false
    ble.stop()
    location.stop()
    emitState()
  }

  private func emitState() {
    radios { [weak self] radios in
      guard let self = self else { return }
      var state = radios
      state["running"] = self.running
      self.events.emit("state", state)
    }
  }

  private func opened(_ id: String) {
    if events.hasListener {
      events.emit("open", ["id": id])
    } else {
      openedAlert = id
    }
  }

  private func onVault(_ result: @escaping FlutterResult, _ work: @escaping (Vault) throws -> Any?) {
    let vault = self.vault
    vaultQueue.async {
      let reply: Any?
      do {
        reply = try work(vault)
      } catch {
        reply = FlutterError(code: "vault", message: error.localizedDescription, details: nil)
      }
      DispatchQueue.main.async { result(reply) }
    }
  }

  @objc private func willTerminate() {
    siren.stop()
    if running { alerts.protectionStopped() }
  }
}

/// Typed access to the arguments of a method call.
private struct Arguments {
  struct Missing: Error {
    let key: String
  }

  private let values: [String: Any]

  init(_ raw: Any?) {
    values = raw as? [String: Any] ?? [:]
  }

  func string(_ key: String) throws -> String { try value(key) }
  func strings(_ key: String) throws -> [String] { try value(key) }
  func bool(_ key: String) throws -> Bool { try value(key) }
  func bytes(_ key: String) throws -> Data { (try value(key) as FlutterStandardTypedData).data }

  private func value<T>(_ key: String) throws -> T {
    guard let value = values[key] as? T else { throw Missing(key: key) }
    return value
  }
}
