import 'package:flutter/material.dart' hide Page;

import '../core/models.dart';
import '../state.dart';
import '../ui/parts.dart';
import '../ui/theme.dart';

/// The disc fills the ring as the signal gets stronger.
class FindScreen extends StatelessWidget {
  const FindScreen(this.device, {super.key});
  final Device device;

  @override
  Widget build(BuildContext context) {
    final s = Scope.of(context);
    final p = Palette.of(context);
    final heard = s.running && s.now - device.last < 20000;
    final strength = heard ? ((device.rssi + 95) / 55).clamp(0.04, 1.0) : 0.0;
    final word = !s.running
        ? 'Not scanning'
        : !heard
        ? 'Lost it'
        : device.rssi > -50
        ? 'Right on top of it'
        : device.rssi > -65
        ? 'Close'
        : device.rssi > -80
        ? 'In the area'
        : 'Far off';
    return Page(
      title: device.title,
      bottom: s.running ? null : Button('Start', tone: Tone.main, onTap: s.startWatching),
      children: [
        const SizedBox(height: 16),
        ExcludeSemantics(
          child: AspectRatio(
            aspectRatio: 1,
            child: TweenAnimationBuilder<double>(
              tween: Tween(end: strength),
              duration: MediaQuery.disableAnimationsOf(context) ? Duration.zero : const Duration(milliseconds: 500),
              curve: Curves.easeOutCubic,
              builder: (_, v, _) => CustomPaint(painter: TargetPainter(v, p)),
            ),
          ),
        ),
        const SizedBox(height: 28),
        Semantics(liveRegion: true, child: Statement(word, align: TextAlign.center)),
        const SizedBox(height: 8),
        Text(
          heard
              ? 'Move a few steps, stop, watch the disc. It updates every few seconds. Walls and bodies weaken the signal.'
              : 'Nothing in the last 20 seconds. Go back to where it was strongest.',
          textAlign: TextAlign.center,
          style: Type.body,
        ),
      ],
    );
  }
}

class TargetPainter extends CustomPainter {
  const TargetPainter(this.fill, this.p);
  final double fill;
  final Palette p;

  @override
  void paint(Canvas canvas, Size size) {
    final c = size.center(Offset.zero);
    final r = size.shortestSide * 0.38;
    final staff = Paint()
      ..color = p.ink
      ..strokeWidth = 5;
    canvas.drawCircle(c, r * fill, Paint()..color = Palette.yellow);
    canvas.drawCircle(
      c,
      r,
      Paint()
        ..color = p.ink
        ..style = PaintingStyle.stroke
        ..strokeWidth = 5,
    );
    canvas.drawLine(Offset(c.dx, c.dy - r * 1.28), Offset(c.dx, c.dy - r), staff);
    canvas.drawLine(Offset(c.dx, c.dy + r), Offset(c.dx, c.dy + r * 1.28), staff);
  }

  @override
  bool shouldRepaint(TargetPainter old) => old.fill != fill || old.p != p;
}
