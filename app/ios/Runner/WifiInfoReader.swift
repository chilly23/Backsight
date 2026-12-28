import Darwin
import Foundation
import Network
import NetworkExtension

/// The Wi-Fi network this phone is on. iOS does not tell apps the DNS servers, signal strength,
/// link speed or channel, so those are left out.
enum WifiInfoReader {
  private static let wifiInterface = "en0"
  private static let gatewayTimeout: TimeInterval = 1

  static var hasAddress: Bool { currentAddress() != nil }

  /// Replies on the main thread.
  static func read(_ done: @escaping ([String: Any]) -> Void) {
    guard let address = currentAddress() else {
      done(["connected": false])
      return
    }
    NEHotspotNetwork.fetchCurrent { network in
      findGateway { gateway in
        var info: [String: Any] = ["connected": true, "ip": address.ip, "prefix": address.prefix]
        if let network = network {
          info["ssid"] = network.ssid
          info["bssid"] = network.bssid
        }
        if let gateway = gateway { info["gateway"] = gateway }
        DispatchQueue.main.async { done(info) }
      }
    }
  }

  private static func findGateway(_ done: @escaping (String?) -> Void) {
    let queue = DispatchQueue(label: "app.backsight.mobile.path")
    let monitor = NWPathMonitor(requiredInterfaceType: .wifi)
    // Only touched on the queue.
    var isAnswered = false
    let answer: (String?) -> Void = { value in
      if isAnswered { return }
      isAnswered = true
      monitor.cancel()
      done(value)
    }
    monitor.pathUpdateHandler = { path in
      let found = path.gateways.lazy.compactMap { endpoint -> String? in
        guard case .hostPort(host: .ipv4(let address), port: _) = endpoint else { return nil }
        return address.rawValue.map { String($0) }.joined(separator: ".")
      }.first
      answer(found)
    }
    monitor.start(queue: queue)
    queue.asyncAfter(deadline: .now() + gatewayTimeout) { answer(nil) }
  }

  private static func currentAddress() -> (ip: String, prefix: Int)? {
    var list: UnsafeMutablePointer<ifaddrs>?
    guard getifaddrs(&list) == 0 else { return nil }
    defer { freeifaddrs(list) }
    var next = list
    while let entry = next {
      next = entry.pointee.ifa_next
      guard String(cString: entry.pointee.ifa_name) == wifiInterface,
        let address = ipv4(entry.pointee.ifa_addr), let mask = ipv4(entry.pointee.ifa_netmask)
      else { continue }
      let ip = address.map { String($0) }.joined(separator: ".")
      return (ip, mask.reduce(0) { $0 + $1.nonzeroBitCount })
    }
    return nil
  }

  private static func ipv4(_ pointer: UnsafeMutablePointer<sockaddr>?) -> [UInt8]? {
    guard let pointer = pointer, pointer.pointee.sa_family == sa_family_t(AF_INET) else { return nil }
    return pointer.withMemoryRebound(to: sockaddr_in.self, capacity: 1) { inet in
      withUnsafeBytes(of: inet.pointee.sin_addr) { Array($0) }
    }
  }
}
