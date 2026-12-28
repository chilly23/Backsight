// Draws the store and iOS icons from the mark in lib/ui/icons.dart.
// flutter test tool/render_art.dart
import 'dart:io';
import 'dart:ui' as ui;

import 'package:backsight/ui/icons.dart';
import 'package:backsight/ui/theme.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

Future<void> _save(String path, Size size, void Function(Canvas) draw) async {
  final recorder = ui.PictureRecorder();
  draw(Canvas(recorder));
  final image = await recorder.endRecording().toImage(size.width.round(), size.height.round());
  // Stores refuse icons with transparency, and these are opaque everywhere.
  final data = await image.toByteData(format: ui.ImageByteFormat.png);
  File(path)
    ..createSync(recursive: true)
    ..writeAsBytesSync(data!.buffer.asUint8List());
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  test('art', () async {
    await (FontLoader('Schibsted Grotesk')..addFont(rootBundle.load('assets/fonts/SchibstedGrotesk.ttf'))).load();
    const mark = MarkPainter(Palette.onYellow, background: Palette.yellow, scale: 0.6);
    for (final (path, side) in [
      ('ios/Runner/Assets.xcassets/AppIcon.appiconset/Icon-1024.png', 1024.0),
      ('../docs/store/art/icon-512.png', 512.0),
    ]) {
      await _save(path, Size.square(side), (c) => mark.paint(c, Size.square(side)));
    }
    const banner = Size(1024, 500);
    await _save('../docs/store/art/feature-1024x500.png', banner, (c) {
      c.drawRect(Offset.zero & banner, Paint()..color = Palette.yellow);
      c.save();
      c.translate(560, -60);
      const MarkPainter(Palette.onYellow, scale: 1).paint(c, const Size(620, 620));
      c.restore();
      final text = TextPainter(
        textDirection: TextDirection.ltr,
        text: TextSpan(
          text: 'Know who\'s\nbehind you',
          style: Type.statement.copyWith(
            fontSize: 84,
            height: 1.02,
            letterSpacing: -2,
            color: Palette.onYellow,
            fontFamily: 'Schibsted Grotesk',
          ),
        ),
      )..layout();
      text.paint(c, Offset(64, (500 - text.height) / 2));
    });
  });
}
