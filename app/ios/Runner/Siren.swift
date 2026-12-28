import AVFoundation

/// A looping two-way sweep that ignores the silent switch. iOS gives apps no way to raise the
/// volume, so it plays at the level the user has set.
final class Siren: NSObject {
  private static let rate = 44_100
  private var player: AVAudioPlayer?

  override init() {
    super.init()
    NotificationCenter.default.addObserver(
      self, selector: #selector(interrupted), name: AVAudioSession.interruptionNotification, object: nil)
  }

  func start() throws {
    guard player == nil else { return }
    let session = AVAudioSession.sharedInstance()
    do {
      try session.setCategory(.playback, mode: .default, options: [])
      try session.setActive(true)
    } catch {
      // From the background iOS refuses to cut off another app's sound, but allows playing over it.
      try session.setCategory(.playback, mode: .default, options: [.mixWithOthers])
      try session.setActive(true)
    }
    let player = try AVAudioPlayer(data: Self.sweep(), fileTypeHint: AVFileType.wav.rawValue)
    player.numberOfLoops = -1
    player.volume = 1
    player.play()
    self.player = player
  }

  func stop() {
    guard let player = player else { return }
    self.player = nil
    player.stop()
    try? AVAudioSession.sharedInstance().setActive(false, options: [.notifyOthersOnDeactivation])
  }

  @objc private func interrupted(_ note: Notification) {
    let raw = note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt
    guard raw == AVAudioSession.InterruptionType.ended.rawValue else { return }
    DispatchQueue.main.async { [weak self] in
      guard let player = self?.player else { return }
      try? AVAudioSession.sharedInstance().setActive(true)
      player.play()
    }
  }

  /// Half a second of 16 bit mono WAV, 1.8 to 3.2 kHz and back.
  private static func sweep() -> Data {
    let count = rate / 2
    let dataSize = UInt32(count * 2)
    var wav = Data()
    func append<T: FixedWidthInteger>(_ value: T) {
      withUnsafeBytes(of: value.littleEndian) { wav.append(contentsOf: $0) }
    }
    wav.append(contentsOf: Array("RIFF".utf8))
    append(36 + dataSize)
    wav.append(contentsOf: Array("WAVEfmt ".utf8))
    append(UInt32(16))
    append(UInt16(1))
    append(UInt16(1))
    append(UInt32(rate))
    append(UInt32(rate * 2))
    append(UInt16(2))
    append(UInt16(16))
    wav.append(contentsOf: Array("data".utf8))
    append(dataSize)

    var phase = 0.0
    for index in 0..<count {
      let position = Double(index) / Double(count)
      let rise = position < 0.5 ? position * 2 : (1 - position) * 2
      phase += 2 * Double.pi * (1800 + 1400 * rise) / Double(rate)
      let wave = 0.8 * sin(phase) + 0.18 * sin(3 * phase)
      append(Int16(wave * Double(Int16.max)))
    }
    return wav
  }
}
