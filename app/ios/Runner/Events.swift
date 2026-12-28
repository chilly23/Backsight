import Flutter
import Foundation

/// Events for Dart, held in a bounded queue while nobody listens. Main thread only.
final class Events: NSObject, FlutterStreamHandler {
  private static let maxWaiting = 120
  private var waiting: [[String: Any]] = []
  private var sink: FlutterEventSink?

  var hasListener: Bool { sink != nil }

  static var now: Int64 { Int64(Date().timeIntervalSince1970 * 1000) }

  func emit(_ type: String, _ fields: [String: Any] = [:]) {
    var event = fields
    event["type"] = type
    if let sink = sink {
      sink(event)
      return
    }
    if waiting.count >= Self.maxWaiting { waiting.removeFirst() }
    waiting.append(event)
  }

  func onListen(withArguments arguments: Any?, eventSink events: @escaping FlutterEventSink) -> FlutterError? {
    sink = events
    waiting.forEach { events($0) }
    waiting.removeAll()
    return nil
  }

  func onCancel(withArguments arguments: Any?) -> FlutterError? {
    sink = nil
    return nil
  }
}
