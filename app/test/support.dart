import 'dart:async';
import 'dart:convert';

import 'package:backsight/core/engine.dart';
import 'package:backsight/core/models.dart';
import 'package:backsight/core/native.dart';
import 'package:backsight/state.dart';
import 'package:flutter/services.dart';

class FakeNative extends Native {
  FakeNative({this.vault, this.ios = false});

  Uint8List? vault;
  final bool ios;
  bool corrupt = false;
  bool on = false;
  bool passes = true;
  bool canCall = true;
  int saves = 0;
  bool hasScreenLock = true;
  Fix? position;

  /// Set to hold the next wipe until it completes.
  Completer<void>? wiping;
  Permissions allowed = const Permissions(Access.granted, Access.granted, Access.granted);
  final log = <String>[];
  final bus = StreamController<Map<Object?, Object?>>.broadcast(sync: true);

  @override
  Stream<Map<Object?, Object?>> events() => bus.stream;
  @override
  Future<DeviceInfo> info() async => DeviceInfo(ios ? 'ios' : 'android', '1.0.0', 'IN', !ios);
  @override
  Future<Permissions> permissions() async => allowed;
  @override
  Future<Permissions> requestPermissions() async => allowed;
  @override
  Future<void> openSettings(String page) async => log.add('settings $page');
  @override
  Future<String?> start() async {
    on = true;
    return null;
  }

  @override
  Future<void> stop() async => on = false;
  @override
  Future<bool> isRunning() async => on;
  @override
  Future<void> setStatus(String title, String body) async => log.add('status $body');
  @override
  Future<void> alert(String id, String title, String body) async => log.add('alert $title | $body');
  @override
  Future<void> cancelAlert(String id) async => log.add('cancel $id');
  @override
  Future<void> siren(bool on) async => log.add('siren $on');
  @override
  Future<void> dial(String number) async {
    if (!canCall) throw PlatformException(code: 'unavailable');
    log.add('dial $number');
  }

  @override
  Future<void> sms(List<String> numbers, String body) async => log.add('sms $numbers $body');
  @override
  Future<void> share(String subject, String text) async => log.add('share $text');
  @override
  Future<bool> exportFile(String name, Uint8List bytes) async {
    log.add('export $name ${bytes.length}');
    return true;
  }

  @override
  Future<Fix?> locate() async {
    log.add('locate');
    return position;
  }

  @override
  Future<WifiInfo> wifiInfo() async => const WifiInfo(
    connected: true,
    ssid: 'Third Wave Coffee',
    bssid: '9c:53:22:0a:41:7e',
    ip: '192.168.1.24',
    gateway: '192.168.1.1',
    prefix: 24,
    dns: ['192.168.1.1'],
    linkMbps: 433,
    freq: 5180,
  );
  @override
  Future<Uint8List?> loadVault() async {
    if (corrupt) throw PlatformException(code: 'vault');
    return vault;
  }

  @override
  Future<void> saveVault(Uint8List bytes) async {
    saves++;
    vault = bytes;
  }

  @override
  Future<void> wipeVault() async {
    await wiping?.future;
    vault = null;
    corrupt = false;
  }

  @override
  Future<bool> authenticate(String reason) async => passes;
  @override
  Future<bool> canAuthenticate() async => hasScreenLock;
  @override
  Future<void> secureScreen(bool on) async => log.add('secure $on');
  @override
  Future<String?> takeOpened() async => null;
}

final noon = DateTime(2026, 12, 27, 14).millisecondsSinceEpoch;

Uint8List savedState({bool lock = false}) => utf8.encode(
  jsonEncode({
    'version': 1,
    'settings':
        (Settings()
              ..accepted = true
              ..appLock = lock
              ..contacts = const [Contact('Meera Nair', '+919880012345'), Contact('Arjun Rao', '+919845098450')])
            .toJson(),
    'sensitivity': 'balanced',
    'days': 7,
    'started': noon,
    'engine': Engine().toJson(),
  }),
);

Map<String, Object?> _ble(
  String id,
  int rssi, {
  String? name,
  String type = 'static',
  int? company,
  String? mfr,
  Map<String, String> data = const {},
}) => {
  'id': id,
  'rssi': rssi,
  'addrType': type,
  'name': name,
  'company': company,
  'mfr': mfr,
  'services': <String>[],
  'serviceData': data,
};

/// A walk through town. A phone and somebody's earbuds come along for part of
/// it; a tag is left behind at the start.
class Journey {
  Journey(this.app, this.native);
  final AppState app;
  final FakeNative native;
  int now = noon;

  void walk(int minutes, {bool tail = true}) {
    for (var s = 0; s < minutes * 60; s += 15) {
      now += 15000;
      final m = (now - noon) / 60000;
      // Stops now and then, turns twice.
      final walked = 75 * (m - (m > 16 ? (m - 16).clamp(0, 6) : 0));
      final north = walked < 900 ? walked : 900.0;
      final east = walked < 900 ? 0.0 : (walked - 900) * 0.9 - (walked > 1500 ? (walked - 1500) * 0.3 : 0);
      native.bus.add({
        'type': 'fix',
        't': now,
        'lat': 12.9716 + north / 111195 + east / 500000,
        'lon': 77.5946 + east / 108000,
        'acc': 9.0,
        'speed': 1.3,
      });
      native.bus.add({
        'type': 'ble',
        't': now,
        'items': [
          if (tail && m > 6) _ble('D4:3A:2C:91:0F:5E', -58 - s % 60 ~/ 15 * 3, name: 'Galaxy A54', company: 0x75),
          if (m > 19) _ble('E1:77:10:42:AB:09', -71, name: 'OnePlus Buds 3'),
          if (m < 5) _ble('C2:10:93:77:01:44', -80, company: 0x4c, mfr: '121910${'00' * 24}'),
          _ble(
            'C8:55:${(m ~/ 3).toRadixString(16).padLeft(2, '0')}:01:02:03',
            -77,
            type: 'resolvable',
            company: 0x4c,
            mfr: '1005011c2a3b44',
          ),
          _ble('F0:12:33:0A:${(m ~/ 5).toRadixString(16).padLeft(2, '0')}:99', -84, name: 'boAt Airdopes 141'),
        ],
      });
      if (s % 30 == 0) {
        native.bus.add({
          'type': 'wifi',
          't': now,
          'items': [
            for (var i = 0; i < 4; i++)
              {
                'bssid': '9c:53:22:0a:${(walked ~/ 300).toRadixString(16).padLeft(2, '0')}:0$i',
                'ssid': ['Third Wave Coffee', 'ACT_5G_2217', 'Airtel_Zerotouch', 'HDFC-Guest'][i],
                'rssi': -55 - i * 9,
                'freq': i.isEven ? 5180 : 2437,
                'security': 'WPA2',
              },
            {
              'bssid': '62:a1:0c:55:01:07',
              'ssid': 'Redmi Note 13',
              'rssi': m > 24 ? -66 : -99,
              'freq': 2437,
              'security': 'WPA2',
            },
          ],
        });
      }
    }
  }
}
