import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../core/models.dart';

/// Backsight's own icons, drawn on a 24 unit grid with one stroke width.
/// M, L, C and Z are as in SVG. O is a circle: centre x, centre y, radius.
/// Commands are absolute.
enum Sign {
  now('O12 12 6.5 M12 2.5 L12 21.5'),
  nearby(
    'M12 12 L12 12.01 M8.2 15.8 C6.1 13.7 6.1 10.3 8.2 8.2 M15.8 8.2 C17.9 10.3 17.9 13.7 15.8 15.8 M5.2 18.8 C1.4 15 1.4 9 5.2 5.2 M18.8 5.2 C22.6 9 22.6 15 18.8 18.8',
  ),
  sos('M12 3 L21.5 20 L2.5 20 Z M12 9.5 L12 14 M12 17 L12 17.01'),
  settings('M3 7 L12 7 M18 7 L21 7 O15 7 2.7 M3 17 L6 17 M12 17 L21 17 O9 17 2.7'),
  phone(
    'M8 2.5 L16 2.5 C17.1 2.5 18 3.4 18 4.5 L18 19.5 C18 20.6 17.1 21.5 16 21.5 L8 21.5 C6.9 21.5 6 20.6 6 19.5 L6 4.5 C6 3.4 6.9 2.5 8 2.5 Z M10.5 18.3 L13.5 18.3',
  ),
  tracker('O12 14 7 M9.5 7.4 L9.5 5 C9.5 3.6 10.6 2.5 12 2.5 C13.4 2.5 14.5 3.6 14.5 5 L14.5 7.4 O12 14 2.2'),
  audio(
    'M4 14 L4 12 C4 7.6 7.6 4 12 4 C16.4 4 20 7.6 20 12 L20 14 M4 14 L7.5 14 L7.5 20 L5.5 20 C4.7 20 4 19.3 4 18.5 Z M20 14 L16.5 14 L16.5 20 L18.5 20 C19.3 20 20 19.3 20 18.5 Z',
  ),
  watch('O12 12 5.5 M9 7.2 L9.6 2.5 L14.4 2.5 L15 7.2 M9 16.8 L9.6 21.5 L14.4 21.5 L15 16.8 M12 9.8 L12 12 L13.6 13'),
  computer('M5 5 L19 5 L19 15.5 L5 15.5 Z M2.5 19 L21.5 19'),
  tv('M3 4.5 L21 4.5 L21 16.5 L3 16.5 Z M8 20 L16 20'),
  car(
    'M3.5 12.5 L5.8 6.5 L18.2 6.5 L20.5 12.5 L20.5 18 L3.5 18 Z M3.5 12.5 L20.5 12.5 M6 18 L6 20.2 M18 18 L18 20.2 M7 15.3 L8 15.3 M16 15.3 L17 15.3',
  ),
  wifi(
    'M2.8 9.2 C8 4.3 16 4.3 21.2 9.2 M6 12.8 C9.4 9.6 14.6 9.6 18 12.8 M9.2 16.2 C10.8 14.7 13.2 14.7 14.8 16.2 M12 19.3 L12 19.31',
  ),
  bluetooth('M7 7.5 L17 16.5 L12 21.2 L12 2.8 L17 7.5 L7 16.5'),
  router(
    'M3 13.5 L21 13.5 L21 19.5 L3 19.5 Z M7 16.5 L7 16.51 M10.5 16.5 L10.5 16.51 M17 13.5 L17 6 M14.2 8 C14.2 6.3 15.4 4.9 17 4.9 C18.6 4.9 19.8 6.3 19.8 8',
  ),
  person('O12 8 4 M4.5 20.5 C4.5 16.8 7.8 14.8 12 14.8 C16.2 14.8 19.5 16.8 19.5 20.5'),
  block('O12 12 8.8 M5.8 5.8 L18.2 18.2'),
  check('M4.5 12.5 L9.8 17.8 L19.5 7'),
  close('M5.5 5.5 L18.5 18.5 M18.5 5.5 L5.5 18.5'),
  back('M14.5 4.5 L7 12 L14.5 19.5'),
  forward('M9.5 5.5 L16 12 L9.5 18.5'),
  add('M12 4.5 L12 19.5 M4.5 12 L19.5 12'),
  trash('M4 6.5 L20 6.5 M9 6.5 L9.6 3.5 L14.4 3.5 L15 6.5 M6 6.5 L7 20.5 L17 20.5 L18 6.5'),
  siren(
    'M4 9.5 L4 14.5 L7.5 14.5 L13 19 L13 5 L7.5 9.5 Z M16.5 9 C18.2 10.7 18.2 13.3 16.5 15 M19 6.2 C22.3 9.4 22.3 14.6 19 17.8',
  ),
  message('M3.5 4.5 L20.5 4.5 L20.5 16.5 L11 16.5 L6.5 20.5 L6.5 16.5 L3.5 16.5 Z'),
  share('M12 15 L12 3 M7.5 7.2 L12 2.8 L16.5 7.2 M5 11.5 L5 20.5 L19 20.5 L19 11.5'),
  pencil('M4 20 L4.8 15.8 L16 4.6 L19.4 8 L8.2 19.2 Z M13.4 7.2 L16.8 10.6');

  const Sign(this.path);
  final String path;

  static Sign forKind(Kind k) => switch (k) {
    Kind.phone => phone,
    Kind.tracker => tracker,
    Kind.audio => audio,
    Kind.watch => watch,
    Kind.computer => computer,
    Kind.tv => tv,
    Kind.car => car,
    Kind.hotspot || Kind.accessPoint => wifi,
    Kind.other => bluetooth,
  };
}

class SignIcon extends StatelessWidget {
  const SignIcon(this.sign, {super.key, required this.color, this.size = 26});
  final Sign sign;
  final Color color;
  final double size;

  @override
  Widget build(BuildContext context) => CustomPaint(size: Size.square(size), painter: _SignPainter(sign, color));
}

final _paths = <Sign, Path>{};

Path _parse(String source) {
  final path = Path();
  for (final m in RegExp(r'([MLCOZ])([^MLCOZ]*)').allMatches(source)) {
    final n = RegExp(r'-?[\d.]+').allMatches(m[2]!).map((x) => double.parse(x[0]!)).toList();
    switch (m[1]) {
      case 'M':
        path.moveTo(n[0], n[1]);
      case 'L':
        path.lineTo(n[0], n[1]);
      case 'C':
        path.cubicTo(n[0], n[1], n[2], n[3], n[4], n[5]);
      case 'O':
        path.addOval(Rect.fromCircle(center: Offset(n[0], n[1]), radius: n[2]));
      case 'Z':
        path.close();
    }
  }
  return path;
}

class _SignPainter extends CustomPainter {
  const _SignPainter(this.sign, this.color);
  final Sign sign;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.scale(size.width / 24);
    canvas.drawPath(
      _paths[sign] ??= _parse(sign.path),
      Paint()
        ..color = color
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1.8
        ..strokeCap = StrokeCap.round
        ..strokeJoin = StrokeJoin.round,
    );
  }

  @override
  bool shouldRepaint(_SignPainter old) => old.sign != sign || old.color != color;
}

/// The mark: a surveyor's sighting target on its staff.
class MarkPainter extends CustomPainter {
  const MarkPainter(this.color, {this.background, this.scale = 0.72});
  final Color color;
  final Color? background;

  /// Height of the staff against the height of the picture.
  final double scale;

  @override
  void paint(Canvas canvas, Size size) {
    if (background != null) canvas.drawRect(Offset.zero & size, Paint()..color = background!);
    final u = size.shortestSide * scale / 60;
    final c = size.center(Offset.zero);
    canvas.drawCircle(
      c,
      20 * u,
      Paint()
        ..color = color
        ..style = PaintingStyle.stroke
        ..strokeWidth = 6 * u,
    );
    canvas.drawArc(Rect.fromCircle(center: c, radius: 20 * u), math.pi / 2, math.pi, true, Paint()..color = color);
    canvas.drawRect(Rect.fromCenter(center: c, width: 6 * u, height: 60 * u), Paint()..color = color);
  }

  @override
  bool shouldRepaint(MarkPainter old) => old.color != color || old.background != background;
}
