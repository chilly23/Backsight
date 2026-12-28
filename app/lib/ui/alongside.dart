import 'dart:math' as math;

import 'package:flutter/material.dart';

import '../core/engine.dart';
import '../core/models.dart';
import '../core/report.dart';
import 'parts.dart';
import 'theme.dart';

class Stretch {
  const Stretch(this.from, this.to);
  final int from;
  final int to;
}

/// Joins minutes less than [slack] minutes apart.
List<Stretch> stretches(List<Sighting> sightings, int from, {int slack = 3}) {
  final out = <Stretch>[];
  for (final s in sightings) {
    if (s.t < from) continue;
    final end = s.t + Engine.minute;
    if (out.isNotEmpty && s.t - out.last.to <= slack * Engine.minute) {
      out[out.length - 1] = Stretch(out.last.from, end);
    } else {
      out.add(Stretch(s.t, end));
    }
  }
  return out;
}

/// The user's journey as a band over time, cut where they reached a new place.
/// Whatever stays with them runs underneath. A line that keeps crossing the
/// cuts is moving with them.
class Alongside extends StatelessWidget {
  const Alongside({
    super.key,
    required this.engine,
    required this.findings,
    required this.now,
    required this.onOpen,
    this.lanes = 4,
  });
  final Engine engine;
  final List<Finding> findings;
  final int now;
  final void Function(Device) onOpen;
  final int lanes;

  @override
  Widget build(BuildContext context) {
    final p = Palette.of(context);
    final journey = engine.watched;
    final oldest = journey.isEmpty ? now : journey.first.t;
    var from = math.max(oldest, now - 120 * Engine.minute);
    from = math.min(from, now - 30 * Engine.minute);
    final cuts = <int>[];
    for (var i = 1; i < journey.length; i++) {
      final a = journey[i - 1], b = journey[i];
      if (b.t >= from && a.place != 0 && b.place != a.place) cuts.add(b.t);
    }
    final shown = findings.take(lanes).toList();

    return Stack(
      children: [
        Positioned.fill(child: CustomPaint(painter: _Cuts(cuts, from, now, p.line))),
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            _name(context, 'You', p.ink),
            SizedBox(
              height: 14,
              child: CustomPaint(
                painter: _Band(stretches(journey, from), from, now, Palette.yellow, 14, cuts: cuts, gap: p.ground),
              ),
            ),
            for (final f in shown) _lane(context, p, f, from),
            const SizedBox(height: 20),
            Row(
              children: [
                Expanded(child: _name(context, clock(from), p.soft)),
                _name(context, 'Now', p.soft),
              ],
            ),
          ],
        ),
      ],
    );
  }

  Widget _name(BuildContext context, String text, Color color, {bool strong = false}) => Align(
    alignment: Alignment.centerLeft,
    widthFactor: 1,
    child: Container(
      color: Palette.of(context).ground,
      padding: const EdgeInsets.only(right: 8, bottom: 4),
      child: Text(
        text,
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: (strong ? Type.strong : Type.body).copyWith(color: color),
      ),
    ),
  );

  Widget _lane(BuildContext context, Palette p, Finding f, int from) {
    final serious = f.level != Level.watch;
    final color = serious ? p.alarm : p.ink;
    return Press(
      label: '${f.device.title}, ${evidence(f)}',
      onTap: () => onOpen(f.device),
      child: Padding(
        padding: const EdgeInsets.only(top: 18),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            _name(context, f.device.title, color, strong: serious),
            SizedBox(
              height: 8,
              child: CustomPaint(
                painter: _Band(stretches(f.device.sightings, from), from, now, color, serious ? 8 : 5),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _Cuts extends CustomPainter {
  const _Cuts(this.cuts, this.from, this.to, this.color);
  final List<int> cuts;
  final int from, to;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final pen = Paint()
      ..color = color
      ..strokeWidth = 1.5;
    for (final c in cuts) {
      final x = size.width * (c - from) / (to - from);
      canvas.drawLine(Offset(x, 28), Offset(x, size.height - 30), pen);
    }
  }

  @override
  bool shouldRepaint(_Cuts old) =>
      old.from != from || old.to != to || old.cuts.length != cuts.length || old.color != color;
}

class _Band extends CustomPainter {
  const _Band(this.parts, this.from, this.to, this.color, this.thickness, {this.cuts = const [], this.gap});
  final List<Stretch> parts;
  final int from, to;
  final Color color;
  final double thickness;
  final List<int> cuts;
  final Color? gap;

  @override
  void paint(Canvas canvas, Size size) {
    final fill = Paint()..color = color;
    final y = size.height / 2;
    double x(int t) => size.width * ((t - from) / (to - from)).clamp(0.0, 1.0);
    for (final s in parts) {
      final left = x(s.from);
      final right = math.max(x(s.to), left + 3);
      canvas.drawRect(Rect.fromLTRB(left, y - thickness / 2, math.min(right, size.width), y + thickness / 2), fill);
    }
    if (gap != null) {
      for (final c in cuts) {
        canvas.drawRect(
          Rect.fromCenter(center: Offset(x(c), y), width: 4, height: thickness + 1),
          Paint()..color = gap!,
        );
      }
    }
  }

  @override
  bool shouldRepaint(_Band old) => true;
}

/// The path walked, with the stretches where the device was heard drawn heavy.
class Trail extends StatelessWidget {
  const Trail({super.key, required this.engine, required this.device});
  final Engine engine;
  final Device device;

  /// The path since shortly before the device first turned up in its history.
  static List<Fix> pathFor(Engine e, Device d) {
    if (d.sightings.isEmpty) return const [];
    final from = math.max(d.sightings.first.t, d.last - 24 * 60 * Engine.minute) - 10 * Engine.minute;
    return [
      for (final f in e.path)
        if (f.t >= from && f.t <= d.last + 10 * Engine.minute) f,
    ];
  }

  @override
  Widget build(BuildContext context) {
    final p = Palette.of(context);
    final path = pathFor(engine, device);
    final minutes = {for (final s in device.sightings) s.t};
    final heard = [
      for (final f in path)
        [for (var i = -2; i <= 2; i++) f.t - f.t % Engine.minute + i * Engine.minute].any(minutes.contains),
    ];
    return Semantics(
      image: true,
      label: 'Drawing of your path. Heavy where ${device.title} was near you.',
      child: AspectRatio(
        aspectRatio: 1.4,
        child: DecoratedBox(
          decoration: BoxDecoration(color: p.surface, borderRadius: BorderRadius.circular(12)),
          child: CustomPaint(painter: _TrailPainter(path, heard, p)),
        ),
      ),
    );
  }
}

class _TrailPainter extends CustomPainter {
  const _TrailPainter(this.path, this.heard, this.p);
  final List<Fix> path;
  final List<bool> heard;
  final Palette p;

  @override
  void paint(Canvas canvas, Size size) {
    if (path.length < 2) return;
    final lat0 = path.first.lat * math.pi / 180;
    final pts = [for (final f in path) Offset(f.lon * math.cos(lat0), -f.lat)];
    var box = Rect.fromPoints(pts.first, pts.first);
    for (final o in pts) {
      box = box.expandToInclude(Rect.fromPoints(o, o));
    }
    const pad = 28.0;
    final scale = math.min(
      (size.width - pad * 2) / math.max(box.width, 1e-5),
      (size.height - pad * 2) / math.max(box.height, 1e-5),
    );
    Offset at(Offset o) => size.center(Offset.zero) + (o - box.center) * scale;

    final thin = Paint()
      ..color = p.soft
      ..strokeWidth = 2
      ..strokeCap = StrokeCap.round;
    final heavy = Paint()
      ..color = p.alarm
      ..strokeWidth = 8
      ..strokeCap = StrokeCap.round;
    for (var i = 1; i < pts.length; i++) {
      final both = heard[i] && heard[i - 1];
      canvas.drawLine(at(pts[i - 1]), at(pts[i]), both ? heavy : thin);
    }
    canvas.drawCircle(at(pts.first), 6, Paint()..color = p.soft);
    canvas.drawCircle(at(pts.last), 10, Paint()..color = p.ink);
    canvas.drawCircle(at(pts.last), 6, Paint()..color = Palette.yellow);
  }

  @override
  bool shouldRepaint(_TrailPainter old) => true;
}
