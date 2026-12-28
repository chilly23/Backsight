import 'dart:convert';

import 'package:backsight/core/classify.dart';
import 'package:backsight/core/emergency.dart';
import 'package:backsight/core/engine.dart';
import 'package:backsight/core/lan.dart';
import 'package:backsight/core/models.dart';
import 'package:backsight/core/report.dart';
import 'package:flutter_test/flutter_test.dart';

const minute = Engine.minute;
final start = DateTime(2026, 12, 27, 14).millisecondsSinceEpoch;

Map<String, Object?> ble(
  String id, {
  int rssi = -60,
  String type = 'static',
  String? name,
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

Map<String, Object?> ap(String bssid, [String ssid = 'Cafe', int rssi = -60]) => {
  'bssid': bssid,
  'ssid': ssid,
  'rssi': rssi,
  'freq': 2437,
  'security': 'WPA2',
};

/// Plays a journey. [metresPerMinute] moves the user north.
int play(
  Engine e,
  int from,
  int minutes,
  List<Map<String, Object?>> Function(int minute) heard, {
  double metresPerMinute = 80,
  double startMetres = 0,
  bool gps = true,
}) {
  for (var s = 0; s < minutes * 60; s += 10) {
    final t = from + s * 1000;
    if (gps) {
      e.onFix(Fix(t, 12.97 + (startMetres + metresPerMinute * s / 60) / 111195, 77.59, 10));
    }
    e.onBluetooth(t, heard(s ~/ 60));
  }
  return from + minutes * 60 * 1000;
}

Finding judge(Engine e, String id, int now) => e.judge(e.devices.values.firstWhere((d) => d.radioId == id), now);

void main() {
  test('a device that walks along is reported', () {
    final e = Engine();
    final now = play(e, start, 25, (_) => [ble('C0:00:00:00:00:01')]);
    final f = judge(e, 'C0:00:00:00:00:01', now);
    expect(f.level, Level.following);
    expect(f.minutes, 24);
    expect(f.places, greaterThanOrEqualTo(3));
    expect(f.metres, greaterThan(800));
  });

  test('sitting still for hours never raises an alarm', () {
    final e = Engine();
    final now = play(e, start, 180, (_) => [ble('C0:00:00:00:00:01')], metresPerMinute: 0);
    expect(judge(e, 'C0:00:00:00:00:01', now).level, Level.clear);
  });

  test('passers-by and fixed networks on a walk stay quiet', () {
    final e = Engine();
    for (var m = 0; m < 40; m++) {
      final t = start + m * minute;
      e.onFix(Fix(t, 12.97 + 80 * m / 111195, 77.59, 10));
      e.onBluetooth(t, [ble('C0:00:00:00:01:${m.toString().padLeft(2, '0')}')]);
      e.onWifi(t, [ap('aa:00:00:00:00:${(m ~/ 4).toString().padLeft(2, '0')}')]);
    }
    final now = start + 40 * minute;
    expect(e.devices.values.map((d) => e.judge(d, now).level).toSet(), {Level.clear});
  });

  test('trusted devices stay quiet and blocked ones alarm at once', () {
    final e = Engine();
    final now = play(e, start, 25, (_) => [ble('C0:00:00:00:00:01'), ble('C0:00:00:00:00:02')]);
    e.devices.values.first.relation = Relation.friend;
    expect(judge(e, 'C0:00:00:00:00:01', now).level, Level.clear);

    final still = Engine();
    final soon = play(still, start, 1, (_) => [ble('C0:00:00:00:00:02')], metresPerMinute: 0);
    still.devices.values.first.relation = Relation.blocked;
    expect(judge(still, 'C0:00:00:00:00:02', soon).level, Level.blocked);
    expect(judge(still, 'C0:00:00:00:00:02', soon + 5 * minute).level, Level.clear);
  });

  test('a finding ends once the device is gone', () {
    final e = Engine();
    final now = play(e, start, 25, (_) => [ble('C0:00:00:00:00:01')]);
    expect(judge(e, 'C0:00:00:00:00:01', now + 11 * minute).level, Level.clear);
  });

  test('safe places do not count', () {
    final e = Engine();
    final now = play(e, start, 25, (_) => [ble('C0:00:00:00:00:01')]);
    for (final p in e.places) {
      p.safe = true;
    }
    expect(judge(e, 'C0:00:00:00:00:01', now).level, Level.clear);
  });

  test('meeting the same device again in separate places is reported', () {
    final e = Engine();
    var t = start;
    for (var i = 0; i < 4; i++) {
      play(e, t, 4, (_) => [ble('C0:00:00:00:00:01')], metresPerMinute: 0, startMetres: i * 900.0);
      t += 60 * minute;
    }
    final now = t - 56 * minute;
    expect(judge(e, 'C0:00:00:00:00:01', now).level, Level.following);
  });

  test('a phone is followed through its address changes', () {
    final e = Engine();
    final now = play(e, start, 40, (m) {
      return [ble('5${m ~/ 13}:00:00:00:00:01', type: 'resolvable', company: 0x4c, mfr: '1005011c2a3b44')];
    });
    expect(e.devices.length, 1);
    final d = e.devices.values.single;
    expect(d.addressChanges, 3);
    expect(e.judge(d, now).level, Level.following);
  });

  test('a crowd changing addresses together is not joined up', () {
    final e = Engine();
    play(e, start, 20, (m) {
      final n = m ~/ 13;
      return [
        ble('5$n:00:00:00:00:01', type: 'resolvable', company: 0x4c, mfr: '1005011c2a3b44'),
        ble('5$n:00:00:00:00:02', type: 'resolvable', company: 0x4c, mfr: '1005011c2a3b44'),
      ];
    });
    expect(e.devices.length, 4);
  });

  test('without position, a change of networks counts as a new place', () {
    final e = Engine();
    var t = start;
    for (var m = 0; m < 30; m++) {
      t = start + m * minute;
      final area = m ~/ 6;
      for (var half = 0; half < 2; half++) {
        final at = t + half * 30000;
        e.onWifi(at, [
          for (var i = 0; i < 6; i++) ap('aa:00:00:00:0$area:0$i'),
          ap('de:00:00:00:00:01', 'Ravi iPhone'),
        ]);
        e.onBluetooth(at, [ble('C0:00:00:00:00:01')]);
      }
    }
    expect(e.places.length, 5);
    expect(judge(e, 'C0:00:00:00:00:01', t).level, Level.following);
    expect(judge(e, 'de:00:00:00:00:01', t).level, Level.following);
    // Going back is not somewhere new.
    for (var i = 1; i < 4; i++) {
      e.onWifi(t + i * minute, [for (var n = 0; n < 6; n++) ap('aa:00:00:00:00:0$n')]);
    }
    expect(e.places.length, 5);
    expect(e.currentPlaceId, 1);
  });

  test('coarse positions are ignored', () {
    final e = Engine()..onFix(Fix(start, 12.97, 77.59, 2000));
    expect(e.places, isEmpty);
  });

  test('a flood of made-up addresses does not push out a real follower', () {
    final e = Engine();
    final now = play(e, start, 25, (_) => [ble('C0:00:00:00:00:01')]);
    String hex(int n) => n.toRadixString(16).padLeft(4, '0');
    for (var i = 0; i < 6000; i++) {
      e.onBluetooth(now + i, [ble('C1:${hex(i)}')]);
    }
    expect(e.devices.length, lessThanOrEqualTo(Engine.maxDevices));
    expect(judge(e, 'C0:00:00:00:00:01', now).level, Level.following);
  });

  test('state survives saving, and expires', () {
    final e = Engine();
    final now = play(e, start, 25, (_) => [ble('C0:00:00:00:00:01', name: 'Buds'), ble('C0:00:00:00:00:02')]);
    e.devices.values.last.relation = Relation.mine;
    final copy = Engine()..restore(jsonDecode(jsonEncode(e.toJson())) as Map<String, dynamic>);
    expect(jsonEncode(copy.toJson()), jsonEncode(e.toJson()));
    expect(judge(copy, 'C0:00:00:00:00:01', now).level, Level.following);
    copy.expire(now + 8 * 24 * 60 * minute);
    expect(copy.devices.values.single.relation, Relation.mine);
    expect(copy.path, isEmpty);
  });

  test('advertisements are recognised', () {
    Traits apple(String hex) => classifyBluetooth(company: 0x4c, mfr: hex);
    final lost = apple('1219${'10'}${'00' * 24}');
    expect((lost.kind, lost.maker, lost.awayFromOwner), (Kind.tracker, 'AirTag', true));
    expect(apple('12021000').awayFromOwner, isFalse);
    expect(apple('1005011c2a3b44').kind, Kind.phone);
    expect(classifyBluetooth(serviceData: {'fd5a': '13aabb'}).awayFromOwner, isTrue);
    expect(classifyBluetooth(serviceData: {'feaa': '41ff'}).maker, 'Google Find Hub');
    expect(classifyBluetooth(name: 'WH-1000XM5').kind, Kind.audio);
    expect(classifyWifi("Priya's iPhone"), Kind.hotspot);
    expect(classifyWifi('70mai_A800'), Kind.car);
    expect(classifyWifi('Airport Free'), Kind.accessPoint);
  });

  test('hostile advertisements do no harm', () {
    for (final hex in ['', '1', 'zz', '12', '12ff00', '1200', '1219', '0'.padRight(511, 'f')]) {
      classifyBluetooth(company: 0x4c, mfr: hex, serviceData: {'fd5a': hex, 'feaa': hex, 'fcb2': hex});
    }
    final e = Engine()..onBluetooth(start, [ble('C0:00:00:00:00:01', name: '\u202e\u0007${'A' * 300}')]);
    expect(e.devices.values.single.name, 'A' * 40);
  });

  test('the network scan never leaves the private subnet', () {
    expect(addressesAround('8.8.8.8', 24), isEmpty);
    expect(addressesAround('nonsense', 24), isEmpty);
    expect(addressesAround('172.32.0.4', 24), isEmpty);
    final wide = addressesAround('10.1.2.3', 8);
    expect(wide.length, 254);
    expect(wide.every((a) => a.startsWith('10.1.2.') && isPrivateAddress(a)), isTrue);
    expect(addressesAround('192.168.1.130', 26).first, '192.168.1.129');
  });

  test('a spot found by its networks gets no twin when GPS arrives', () {
    for (final known in [false, true]) {
      final e = Engine()..sensitivity = Sensitivity.high;
      if (known) e.onFix(Fix(start - 60 * minute, 12.97, 77.59, 10));
      final nets = [for (var i = 0; i < 4; i++) ap('aa:00:00:00:00:0$i', 'Office $i')];
      for (var s = 0; s < 40 * 60; s += 30) {
        final t = start + s * 1000;
        e.onWifi(t, nets);
        e.onBluetooth(t, [ble('C0:00:00:00:00:01')]);
        if (s > 120) e.onFix(Fix(t, 12.97, 77.59, 20));
      }
      expect(e.places.length, 1);
      expect(judge(e, 'C0:00:00:00:00:01', start + 40 * minute).level, Level.clear);
    }
  });

  test('a store full of old devices does not hide a new follower', () {
    final e = Engine();
    final before = start - 48 * 60 * minute;
    String hex(int n) => n.toRadixString(16).padLeft(4, '0');
    final crowd = [for (var i = 0; i < Engine.maxDevices; i++) ble('C2:${hex(i)}')];
    for (var m = 0; m < 5; m++) {
      e.onBluetooth(before + m * minute, crowd);
    }
    final now = play(
      e,
      start,
      25,
      (m) => [ble('C0:00:00:00:00:01'), for (var i = 0; i < 40; i++) ble('C3:${hex(m * 40 + i)}')],
    );
    expect(e.devices.length, lessThanOrEqualTo(Engine.maxDevices));
    expect(judge(e, 'C0:00:00:00:00:01', now).level, Level.following);
  });

  test('a choice about a dropped or joined device is not lost', () {
    final e = Engine();
    play(e, start, 1, (_) => [ble('C0:00:00:00:00:01')]);
    final held = e.devices.values.single;
    e.forget(held);
    expect(e.find(held), isNull);
    e.keep(held).relation = Relation.blocked;
    e.onBluetooth(start + 2 * minute, [ble('C0:00:00:00:00:01')]);
    expect(judge(e, 'C0:00:00:00:00:01', start + 2 * minute).level, Level.blocked);

    e.forget(held);
    e.onBluetooth(start + 3 * minute, [ble('C0:00:00:00:00:01')]);
    expect(identical(e.keep(held), e.devices.values.single), isTrue);
  });

  test('setting the clock back does not hide a follower', () {
    final e = Engine();
    final t = play(e, start, 15, (_) => [ble('C0:00:00:00:00:01')]);
    final now = play(e, t - 60 * minute, 10, (_) => [ble('C0:00:00:00:00:01')], startMetres: 1200);
    final f = judge(e, 'C0:00:00:00:00:01', now);
    expect(f.level, Level.following);
    expect(f.minutes, 24);
    final times = [for (final s in f.device.sightings) s.t];
    expect(times, [...times]..sort());
  });

  test('a report sent days later still tells what happened', () {
    final e = Engine();
    play(e, start, 25, (_) => [ble('C0:00:00:00:00:01')]);
    expect(
      buildReport(e, e.devices.values.single, start + 48 * 60 * minute),
      contains('Latest stretch together: 24 minutes, '),
    );
  });

  test('the help text is honest about an old or rough position', () {
    expect(helpMessage(null, start), isNot(contains('position')));
    expect(helpMessage(Fix(start, 12.5, 77.5, 10), start + minute), contains('My position at 14:00: https'));
    expect(
      helpMessage(Fix(start - 24 * 60 * minute, 12.5, 77.5, 640), start),
      contains('last known position, from 26 Dec, 14:00, within about 700 m: https'),
    );
  });

  test('emergency numbers', () {
    expect(emergencyNumberFor('IN'), '112');
    expect(emergencyNumberFor('US'), '911');
    expect(emergencyNumberFor(''), '112');
  });
}
