import 'package:flutter/services.dart';

import 'models.dart';

enum Access { granted, denied, blocked }

class Permissions {
  const Permissions(this.location, this.nearby, this.notifications);
  final Access location;
  final Access nearby;
  final Access notifications;

  bool get canWatch => location == Access.granted && nearby == Access.granted;

  static Permissions from(Map<Object?, Object?>? m) {
    Access read(String k) => Access.values.asNameMap()[m?[k]] ?? Access.denied;
    return Permissions(read('location'), read('nearby'), read('notifications'));
  }
}

class DeviceInfo {
  const DeviceInfo(this.platform, this.version, this.country, this.wifiScan);
  final String platform;
  final String version;
  final String country;
  final bool wifiScan;
}

class WifiInfo {
  const WifiInfo({
    required this.connected,
    this.ssid,
    this.bssid,
    this.ip,
    this.gateway,
    this.prefix,
    this.dns = const [],
    this.linkMbps,
    this.freq,
    this.vpn = false,
  });
  final bool connected;
  final String? ssid;
  final String? bssid;
  final String? ip;
  final String? gateway;
  final int? prefix;
  final List<String> dns;
  final int? linkMbps;
  final int? freq;

  /// This app's traffic goes through a VPN, not straight onto the Wi-Fi.
  final bool vpn;
}

/// The Android and iOS side. See docs/CONTRACT.md.
class Native {
  const Native();
  static const _methods = MethodChannel('backsight/native');
  static const _events = EventChannel('backsight/events');

  Stream<Map<Object?, Object?>> events() => _events.receiveBroadcastStream().map((e) => e as Map<Object?, Object?>);

  Future<Map<Object?, Object?>?> _map(String method) => _methods.invokeMethod<Map<Object?, Object?>>(method);

  Future<DeviceInfo> info() async {
    final m = await _map('info') ?? const {};
    return DeviceInfo(
      m['platform'] as String? ?? '',
      m['version'] as String? ?? '',
      m['country'] as String? ?? '',
      m['wifiScan'] as bool? ?? false,
    );
  }

  Future<Permissions> permissions() async => Permissions.from(await _map('permissions'));
  Future<Permissions> requestPermissions() async => Permissions.from(await _map('requestPermissions'));
  Future<void> openSettings(String page) => _methods.invokeMethod('openSettings', {'page': page});

  Future<String?> start() async {
    final m = await _map('start') ?? const {};
    if (m['ok'] == true) return null;
    return m['error'] as String? ?? 'Watching could not start';
  }

  Future<void> stop() => _methods.invokeMethod('stop');
  Future<bool> isRunning() async => await _methods.invokeMethod<bool>('isRunning') ?? false;
  Future<void> setStatus(String title, String body) =>
      _methods.invokeMethod('setStatus', {'title': title, 'body': body});
  Future<void> alert(String id, String title, String body) =>
      _methods.invokeMethod('alert', {'id': id, 'title': title, 'body': body});
  Future<void> cancelAlert(String id) => _methods.invokeMethod('cancelAlert', {'id': id});
  Future<void> siren(bool on) => _methods.invokeMethod('siren', {'on': on});
  Future<void> dial(String number) => _methods.invokeMethod('dial', {'number': number});
  Future<void> sms(List<String> numbers, String body) =>
      _methods.invokeMethod('sms', {'numbers': numbers, 'body': body});
  Future<void> share(String subject, String text) => _methods.invokeMethod('share', {'subject': subject, 'text': text});

  /// Lets the user choose where to save. False if they backed out.
  Future<bool> exportFile(String name, Uint8List bytes) async =>
      await _methods.invokeMethod<bool>('exportFile', {'name': name, 'bytes': bytes}) ?? false;

  /// One position, taken now. Null if there is none within a few seconds.
  Future<Fix?> locate() async {
    final m = await _map('locate');
    if (m == null) return null;
    double read(String k) => (m[k] as num).toDouble();
    return Fix(m['t'] as int, read('lat'), read('lon'), read('acc'));
  }

  Future<WifiInfo> wifiInfo() async {
    final m = await _map('wifiInfo') ?? const {};
    return WifiInfo(
      connected: m['connected'] as bool? ?? false,
      ssid: m['ssid'] as String?,
      bssid: m['bssid'] as String?,
      ip: m['ip'] as String?,
      gateway: m['gateway'] as String?,
      prefix: m['prefix'] as int?,
      dns: (m['dns'] as List?)?.cast<String>() ?? const [],
      linkMbps: m['linkMbps'] as int?,
      freq: m['freq'] as int?,
      vpn: m['vpn'] as bool? ?? false,
    );
  }

  Future<Uint8List?> loadVault() => _methods.invokeMethod<Uint8List>('loadVault');
  Future<void> saveVault(Uint8List bytes) => _methods.invokeMethod('saveVault', {'bytes': bytes});
  Future<void> wipeVault() => _methods.invokeMethod('wipeVault');
  Future<bool> authenticate(String reason) async =>
      await _methods.invokeMethod<bool>('authenticate', {'reason': reason}) ?? false;
  Future<bool> canAuthenticate() async => await _methods.invokeMethod<bool>('canAuthenticate') ?? false;
  Future<void> secureScreen(bool on) => _methods.invokeMethod('secureScreen', {'on': on});
  Future<String?> takeOpened() => _methods.invokeMethod<String>('takeOpened');
}
