import 'package:flutter/material.dart';

/// Graphite neutrals, the yellow of survey markers for the one action that
/// matters, red for a tail.
class Palette extends ThemeExtension<Palette> {
  const Palette({
    required this.ground,
    required this.surface,
    required this.raised,
    required this.ink,
    required this.soft,
    required this.line,
    required this.alarm,
    required this.onAlarm,
  });

  final Color ground, surface, raised, ink, soft, line, alarm, onAlarm;

  static const yellow = Color(0xFFF2C81D);
  static const onYellow = Color(0xFF171816);

  static const light = Palette(
    ground: Color(0xFFF6F6F4),
    surface: Color(0xFFFFFFFF),
    raised: Color(0xFFE8E8E4),
    ink: Color(0xFF171816),
    soft: Color(0xFF55574F),
    line: Color(0x1F171816),
    alarm: Color(0xFFBC2A18),
    onAlarm: Color(0xFFFFFFFF),
  );

  static const dark = Palette(
    ground: Color(0xFF141513),
    surface: Color(0xFF1E1F1C),
    raised: Color(0xFF2C2E2A),
    ink: Color(0xFFF0F0EB),
    soft: Color(0xFFABADA5),
    line: Color(0x24F0F0EB),
    alarm: Color(0xFFFF7B66),
    onAlarm: Color(0xFF171816),
  );

  static Palette of(BuildContext context) => Theme.of(context).extension<Palette>()!;

  @override
  Palette copyWith() => this;

  @override
  Palette lerp(Palette? other, double t) => t < 0.5 ? this : other ?? this;
}

abstract final class Type {
  static const family = 'Schibsted Grotesk';
  static const statement = TextStyle(
    fontFamily: family,
    fontSize: 38,
    height: 42 / 38,
    fontWeight: FontWeight.w600,
    letterSpacing: -0.8,
  );
  static const title = TextStyle(
    fontFamily: family,
    fontSize: 28,
    height: 34 / 28,
    fontWeight: FontWeight.w600,
    letterSpacing: -0.4,
  );
  static const heading = TextStyle(fontFamily: family, fontSize: 20, height: 26 / 20, fontWeight: FontWeight.w600);
  static const body = TextStyle(fontFamily: family, fontSize: 17, height: 24 / 17, fontWeight: FontWeight.w400);
  static const strong = TextStyle(fontFamily: family, fontSize: 17, height: 24 / 17, fontWeight: FontWeight.w600);
}

ThemeData buildTheme(Brightness brightness) {
  final p = brightness == Brightness.light ? Palette.light : Palette.dark;
  final base = ThemeData(
    brightness: brightness,
    fontFamily: Type.family,
    scaffoldBackgroundColor: p.ground,
    splashFactory: NoSplash.splashFactory,
    highlightColor: Colors.transparent,
    colorScheme: ColorScheme.fromSeed(
      seedColor: Palette.yellow,
      brightness: brightness,
      primary: p.ink,
      onPrimary: p.ground,
      surface: p.ground,
      onSurface: p.ink,
      error: p.alarm,
    ),
    textSelectionTheme: TextSelectionThemeData(
      cursorColor: p.ink,
      selectionColor: Palette.yellow.withValues(alpha: 0.45),
      selectionHandleColor: p.ink,
    ),
    extensions: [p],
  );
  return base.copyWith(
    textTheme: base.textTheme
        .apply(bodyColor: p.ink, displayColor: p.ink)
        .copyWith(bodyMedium: Type.body.copyWith(color: p.ink)),
  );
}
