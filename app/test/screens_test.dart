import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:backsight/core/models.dart';
import 'package:backsight/core/native.dart';
import 'package:backsight/main.dart';
import 'package:backsight/state.dart';
import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

import 'support.dart';

final _shot = GlobalKey();

/// `--dart-define=SHOTS=folder` saves a picture of each screen.
const _shots = String.fromEnvironment('SHOTS');

Future<(AppState, FakeNative, Journey)> open(
  WidgetTester tester, {
  bool fresh = false,
  bool lock = false,
  bool ios = false,
  Brightness look = Brightness.light,
  Size size = const Size(390, 844),
  double text = 1,
}) async {
  tester.view
    ..physicalSize = size * 2
    ..devicePixelRatio = 2;
  tester.platformDispatcher
    ..platformBrightnessTestValue = look
    ..textScaleFactorTestValue = text;
  addTearDown(tester.view.reset);
  addTearDown(tester.platformDispatcher.clearAllTestValues);

  final native = FakeNative(
    vault: fresh ? null : savedState(lock: lock),
    ios: ios,
  );
  late Journey journey;
  final app = AppState(native: native, clock: () => journey.now);
  journey = Journey(app, native);
  await app.load();
  _open.add(app);
  await tester.pumpWidget(
    RepaintBoundary(
      key: _shot,
      child: BacksightApp(state: app),
    ),
  );
  await tester.pumpAndSettle();
  return (app, native, journey);
}

final _open = <AppState>[];

/// Closes the app inside the test, where its timer is still counted.
void screenTest(String name, Future<void> Function(WidgetTester) body) => testWidgets(name, (tester) async {
  try {
    await body(tester);
  } finally {
    await tester.pumpWidget(const SizedBox());
    for (final app in _open) {
      app.dispose();
    }
    _open.clear();
  }
});

Future<void> shoot(WidgetTester tester, String name) async {
  if (_shots.isEmpty) return;
  final boundary = _shot.currentContext!.findRenderObject()! as RenderRepaintBoundary;
  await tester.runAsync(() async {
    final image = await boundary.toImage(pixelRatio: 2);
    final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
    File('$_shots/$name.png')
      ..createSync(recursive: true)
      ..writeAsBytesSync(bytes!.buffer.asUint8List());
  });
}

Future<void> tapText(WidgetTester tester, String text) async {
  final target = find.text(text);
  if (target.evaluate().isEmpty) {
    await tester.scrollUntilVisible(
      find.text(text),
      200,
      scrollable: find.byWidgetPredicate((w) => w is Scrollable && w.axisDirection == AxisDirection.down).last,
    );
  }
  await tester.ensureVisible(target.last);
  await tester.pumpAndSettle();
  await tester.tap(target.last);
  await tester.pumpAndSettle();
}

/// The tabs carry semantic labels, so they are found by their place.
Future<void> tab(WidgetTester tester, String name) async {
  await tester.tap(find.text(name).last);
  await tester.pumpAndSettle();
}

Future<void> letTextLoad(WidgetTester tester) async {
  await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
  await tester.pumpAndSettle();
}

void main() {
  setUpAll(() async {
    final loader = FontLoader('Schibsted Grotesk')..addFont(rootBundle.load('assets/fonts/SchibstedGrotesk.ttf'));
    await loader.load();
  });

  screenTest('first run: terms, disclosure, then the app', (tester) async {
    final (app, native, _) = await open(tester, fresh: true);
    await shoot(tester, '01-welcome');
    await tapText(tester, 'I accept the terms');
    expect(app.settings.accepted, isFalse);
    await shoot(tester, '02-location');
    await tapText(tester, 'Agree');
    expect(app.phase, Phase.ready);
    expect(jsonDecode(utf8.decode(native.vault!))['settings']['accepted'], isTrue);
    await shoot(tester, '03-off');
  });

  screenTest('a tail raises one alert and can be blocked', (tester) async {
    final (app, native, journey) = await open(tester);
    await tapText(tester, 'Start');
    expect(app.running, isTrue);
    journey.walk(4);
    await tester.pumpAndSettle();
    expect(find.text('No tail found'), findsOneWidget);
    await shoot(tester, '04-clear');
    journey.walk(14);
    await tester.pumpAndSettle();
    await shoot(tester, '05-sticking');
    journey.walk(18);
    await tester.pumpAndSettle();
    expect(find.text('You’ve got a tail'), findsOneWidget);
    expect(native.log.where((l) => l.startsWith('alert')).length, 1);
    expect(native.log, contains('status 1 device moving with you'));
    await shoot(tester, '06-tail');

    await tapText(tester, 'Check it');
    await shoot(tester, '07-device');
    await tapText(tester, 'Get help');
    expect(find.text('Siren'), findsOneWidget);
    await shoot(tester, '07b-help');
    await tester.tap(find.bySemanticsLabel('Back'));
    await tester.pumpAndSettle();
    await tester.drag(find.byType(ListView).last, const Offset(0, 600));
    await tester.pumpAndSettle();
    await tapText(tester, 'Block');
    await shoot(tester, '08-block');
    await tapText(tester, 'Block');
    final d = app.engine.devices.values.firstWhere((d) => d.name == 'Galaxy A54');
    expect(d.relation, Relation.blocked);
    await tapText(tester, 'Send the evidence');
    expect(native.log.last, contains('Address: D4:3A:2C:91:0F:5E'));
    await tapText(tester, 'Find it');
    await shoot(tester, '09-find');
  });

  screenTest('trusting a device clears the alarm', (tester) async {
    final (app, native, journey) = await open(tester);
    await tapText(tester, 'Start');
    journey.walk(36);
    await tester.pumpAndSettle();
    await tapText(tester, 'I know it');
    await shoot(tester, '10-known');
    await tapText(tester, 'Someone with me');
    expect(find.text('You’ve got a tail'), findsNothing);
    expect(native.log.any((l) => l.startsWith('cancel')), isTrue);
    expect(app.engine.devices.values.where((d) => d.relation == Relation.friend).length, 1);
  });

  screenTest('nearby, network, SOS and settings', (tester) async {
    final (app, native, journey) = await open(tester);
    await tapText(tester, 'Start');
    journey.walk(36);
    await tester.pumpAndSettle();
    await tab(tester, 'Nearby');
    await shoot(tester, '11-nearby');
    await tapText(tester, 'Wi-Fi');
    await shoot(tester, '12-wifi');
    await tapText(tester, 'My network');
    expect(find.text('192.168.1.24'), findsOneWidget);
    await shoot(tester, '13-network');
    await tab(tester, 'SOS');
    await shoot(tester, '14-sos');
    await tapText(tester, 'Call 112');
    expect(native.log.last, 'dial 112');
    native.canCall = false;
    await tapText(tester, 'Call 112');
    expect(find.textContaining('can’t make calls'), findsOneWidget);
    await tapText(tester, 'Text my position');
    expect(find.textContaining('can’t make calls'), findsNothing);
    expect(native.log.last, allOf(contains('+919880012345'), contains('https://maps.google.com/?q=12.9')));
    await tapText(tester, 'Siren');
    expect(app.siren, isTrue);
    await tapText(tester, 'Kill the siren');
    expect(native.log.last, 'siren false');
    await tapText(tester, 'If you’re being followed');
    await letTextLoad(tester);
    await shoot(tester, '15-safety');
    await tester.tap(find.bySemanticsLabel('Back'));
    await tester.pumpAndSettle();
    await tab(tester, 'Settings');
    await shoot(tester, '16-settings');
    await tapText(tester, 'High');
    expect(app.engine.sensitivity, Sensitivity.high);
    await tapText(tester, 'Export everything');
    expect(native.log.last, startsWith('export backsight-2026-12-27.json'));
    await tapText(tester, 'Erase everything');
    await tapText(tester, 'Erase');
    expect(native.vault, isNull);
    expect(app.phase, Phase.welcome);
    expect(app.engine.devices, isEmpty);
  });

  screenTest('dark', (tester) async {
    final (_, _, journey) = await open(tester, look: Brightness.dark);
    await tapText(tester, 'Start');
    journey.walk(36);
    await tester.pumpAndSettle();
    await shoot(tester, '20-dark-tail');
    await tapText(tester, 'Check it');
    await shoot(tester, '21-dark-device');
    await tester.tap(find.bySemanticsLabel('Back'));
    await tester.pumpAndSettle();
    await tab(tester, 'SOS');
    await shoot(tester, '22-dark-sos');
  });

  for (final look in Brightness.values) {
    screenTest('contrast, ${look.name}', (tester) async {
      final handle = tester.ensureSemantics();
      // Tall enough that no text is cut by the edge, which would misread.
      final (_, _, journey) = await open(tester, look: look, size: const Size(390, 2200));
      await tapText(tester, 'Start');
      journey.walk(36);
      await tester.pumpAndSettle();
      await expectLater(tester, meetsGuideline(textContrastGuideline));
      for (final t in ['Nearby', 'SOS', 'Settings']) {
        await tab(tester, t);
        await expectLater(tester, meetsGuideline(textContrastGuideline));
      }
      handle.dispose();
    });
  }

  screenTest('app lock covers everything until it is passed', (tester) async {
    tester.view.physicalSize = const Size(780, 1688);
    final (app, native, journey) = await open(tester, lock: true);
    // The lock screen asks by itself, and the fake lets the user in.
    expect(app.phase, Phase.ready);
    native.passes = false;
    app.didChangeAppLifecycleState(AppLifecycleState.paused);
    journey.now += 31000;
    app.didChangeAppLifecycleState(AppLifecycleState.resumed);
    await tester.pumpAndSettle();
    expect(app.phase, Phase.locked);
    await shoot(tester, '23-locked');
    await tapText(tester, 'Unlock');
    expect(app.phase, Phase.locked);
    native.passes = true;
    await tapText(tester, 'Unlock');
    expect(app.phase, Phase.ready);
  });

  screenTest('the lock holds when the clock is set back, and says why it is stuck', (tester) async {
    final (app, native, journey) = await open(tester, lock: true, size: const Size(320, 640), text: 2);
    native
      ..passes = false
      ..hasScreenLock = false;
    app.didChangeAppLifecycleState(AppLifecycleState.paused);
    journey.now -= 60 * 60000;
    app.didChangeAppLifecycleState(AppLifecycleState.resumed);
    await tester.pumpAndSettle();
    expect(app.phase, Phase.locked);
    await shoot(tester, '24-locked-stuck');
    await tapText(tester, 'Set a screen lock');
    expect(native.log.last, 'settings security');
    await tapText(tester, 'Siren');
    expect(native.log.last, 'siren true');

    native.passes = true;
    await app.unlock();
    app.didChangeAppLifecycleState(AppLifecycleState.paused);
    await tester.pump(const Duration(seconds: 31));
    expect(app.phase, Phase.locked);
    app.didChangeAppLifecycleState(AppLifecycleState.resumed);
  });

  screenTest('nothing saved during an erase survives it', (tester) async {
    final (app, native, journey) = await open(tester);
    await tapText(tester, 'Start');
    journey.walk(10);
    native.wiping = Completer<void>();
    final erased = app.eraseAll();
    await tester.pump();
    app.didChangeAppLifecycleState(AppLifecycleState.paused);
    await app.save();
    native.wiping!.complete();
    await erased;
    app.didChangeAppLifecycleState(AppLifecycleState.resumed);
    await tester.pumpAndSettle();
    expect(native.vault, isNull);
    expect(app.phase, Phase.welcome);
  });

  screenTest('SOS gets a position with protection off', (tester) async {
    final (app, native, journey) = await open(tester);
    await tab(tester, 'SOS');
    await tapText(tester, 'Text my position');
    expect(native.log.last, allOf(contains('Call me now.'), isNot(contains('maps'))));
    native.position = Fix(journey.now, 12.5, 77.5, 12);
    await tapText(tester, 'Text my position');
    expect(native.log.last, contains('My position at 14:00: https://maps.google.com/?q=12.50000,77.50000'));
    expect(app.locating, isFalse);
  });

  screenTest('says so when alerts or scanning cannot work', (tester) async {
    final (app, native, _) = await open(tester);
    native.allowed = const Permissions(Access.granted, Access.granted, Access.denied);
    await app.refreshPermissions();
    await tapText(tester, 'Start');
    expect(find.textContaining('Notifications are off'), findsOneWidget);
    native.bus.add({'type': 'state', 'running': true, 'bluetooth': true, 'wifi': true, 'location': false});
    await tester.pumpAndSettle();
    expect(native.log, contains('status Location is off. Not scanning.'));
    expect(native.log.any((l) => l.startsWith('alert Location is off')), isTrue);
  });

  screenTest('a damaged file is never overwritten', (tester) async {
    final native = FakeNative()..corrupt = true;
    final app = AppState(native: native, clock: () => noon);
    _open.add(app);
    await app.load();
    await tester.pumpWidget(BacksightApp(state: app));
    await tester.pumpAndSettle();
    expect(find.text('Your records won’t open'), findsOneWidget);
    await app.save();
    expect(native.saves, 0);
    await tapText(tester, 'Erase and start over');
    expect(app.phase, Phase.damaged);
    await tapText(tester, 'Erase');
    expect(app.phase, Phase.welcome);
  });

  for (final look in Brightness.values) {
    screenTest('small phone, double size text and labels, ${look.name}', (tester) async {
      final handle = tester.ensureSemantics();
      final (_, _, journey) = await open(tester, look: look, size: const Size(320, 640), text: 2);
      Future<void> check(String name) async {
        await shoot(tester, '30-large-$name-${look.name}');
        await expectLater(tester, meetsGuideline(androidTapTargetGuideline));
        await expectLater(tester, meetsGuideline(labeledTapTargetGuideline));
      }

      await check('off');
      await tapText(tester, 'Start');
      journey.walk(36);
      await tester.pumpAndSettle();
      await check('tail');
      for (final t in ['Nearby', 'SOS', 'Settings']) {
        await tab(tester, t);
        await check(t);
      }
      await tab(tester, 'Now');
      await tapText(tester, 'Check it');
      await check('device');
      handle.dispose();
    });
  }
}
