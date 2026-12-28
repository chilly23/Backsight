import 'package:flutter/material.dart' hide Page;

import '../core/models.dart';
import '../core/native.dart';
import '../core/report.dart';
import '../state.dart';
import '../ui/alongside.dart';
import '../ui/icons.dart';
import '../ui/parts.dart';
import '../ui/theme.dart';
import 'device.dart';
import 'find.dart';

class NowScreen extends StatelessWidget {
  const NowScreen({super.key});

  @override
  Widget build(BuildContext context) {
    final s = Scope.of(context);
    final p = Palette.of(context);
    final worst = s.findings.where((f) => f.level != Level.watch).firstOrNull;
    final watch = s.findings.where((f) => f.level == Level.watch).length;
    final radio = _radioProblem(s);

    final (String title, String detail) = switch (worst) {
      final f? when f.level == Level.blocked => ('${f.device.title} is back', 'You blocked it. It’s near you now.'),
      final f? => (
        'You’ve got a tail',
        '${f.device.title}. ${_capital(evidence(f))}. Could be someone on your route. Check it.',
      ),
      null when !s.running => ('You’re not covered', 'Turn it on before you move.'),
      null when watch > 0 => (
        watch == 1 ? 'One is sticking with you' : '$watch are sticking with you',
        'Too early to call. Keep moving.',
      ),
      null => ('No tail found', _since(s)),
    };

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Expanded(
          child: ListView(
            padding: const EdgeInsets.fromLTRB(24, 32, 24, 24),
            children: [
              Semantics(liveRegion: true, child: Statement(title, color: worst == null ? p.ink : p.alarm)),
              const SizedBox(height: 12),
              Text(detail, style: Type.body),
              if (worst != null) ...[
                const SizedBox(height: 20),
                Pair(
                  Button('Check it', tone: Tone.alarm, onTap: () => Page.open(context, DeviceScreen(worst.device))),
                  Button('I know it', onTap: () => showKnown(context, worst.device)),
                ),
              ],
              if (s.problem != null) _Notice(s.problem!, 'Open settings', () => s.native.openSettings('app')),
              if (radio != null) _Notice(radio.$1, 'Turn on', () => s.native.openSettings(radio.$2)),
              if (s.running && s.permissions.notifications != Access.granted)
                _Notice(
                  'Notifications are off. A tail won’t reach you unless you’re looking at this screen.',
                  'Open settings',
                  () => s.native.openSettings('app'),
                ),
              const SizedBox(height: 40),
              if (s.running || s.findings.isNotEmpty || s.engine.watched.isNotEmpty)
                Alongside(
                  engine: s.engine,
                  findings: s.findings,
                  now: s.now,
                  onOpen: (d) => Page.open(context, DeviceScreen(d)),
                )
              else
                ExcludeSemantics(
                  child: SizedBox(height: 300, child: CustomPaint(painter: TargetPainter(0, p))),
                ),
              if (s.running && s.findings.isEmpty)
                Padding(
                  padding: const EdgeInsets.only(top: 24),
                  child: Text(
                    'The bar is you. Each cut is a new place. Anything that stays with you shows up as a line under it.',
                    style: Type.body.copyWith(color: p.soft),
                  ),
                ),
              if (s.isIos)
                Padding(
                  padding: const EdgeInsets.only(top: 24),
                  child: Text(
                    'Keep Backsight open. iPhone cuts off scanning when the screen is locked or another app is in front.',
                    style: Type.body.copyWith(color: p.soft),
                  ),
                ),
            ],
          ),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(24, 8, 24, 16),
          child: s.running
              ? Button('Stop', onTap: s.stopWatching)
              : Button('Start', tone: Tone.main, tall: true, onTap: s.startWatching),
        ),
      ],
    );
  }

  static String _capital(String t) => t[0].toUpperCase() + t.substring(1);

  static String _since(AppState s) {
    final places = {
      for (final w in s.engine.watched)
        if (w.t >= s.startedAt - 60000 && w.place != 0) w.place,
    };
    final checked = s.engine.devices.values.where((d) => d.last >= s.startedAt).length;
    return 'On since ${when(s.startedAt, s.now)}. ${_capital(count(checked, 'device'))} checked'
        '${places.length > 1 ? ' in ${places.length} places' : ''}.';
  }

  static (String, String)? _radioProblem(AppState s) {
    if (!s.running) return null;
    if (!s.locationOn) return ('Location is off. Turn it on or this won’t work.', 'location');
    if (!s.bluetoothOn) return ('Bluetooth is off. Phones and trackers are invisible without it.', 'bluetooth');
    if (!s.wifiOn && s.info.wifiScan) return ('Wi-Fi is off. Hotspots are invisible without it.', 'wifi');
    return null;
  }
}

class _Notice extends StatelessWidget {
  const _Notice(this.text, this.action, this.onTap);
  final String text;
  final String action;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) => Container(
    margin: const EdgeInsets.only(top: 24),
    padding: const EdgeInsets.all(16),
    decoration: BoxDecoration(color: Palette.of(context).surface, borderRadius: BorderRadius.circular(12)),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(text, style: Type.body),
        const SizedBox(height: 12),
        Button(action, onTap: onTap),
      ],
    ),
  );
}

Future<void> showKnown(BuildContext context, Device d) {
  final s = Scope.of(context);
  void set(BuildContext panel, void Function() action) {
    action();
    Navigator.pop(panel);
  }

  return showPanel(
    context,
    title: 'Whose is it?',
    text: d.changesAddress
        ? 'This device changes its radio address, so it may turn up again as a new one.'
        : 'It won’t set off the alarm again.',
    children: [
      Builder(
        builder: (c) =>
            Button('It’s mine', sign: Sign.check, onTap: () => set(c, () => s.setRelation(d, Relation.mine))),
      ),
      Builder(
        builder: (c) =>
            Button('Someone with me', sign: Sign.person, onTap: () => set(c, () => s.setRelation(d, Relation.friend))),
      ),
      Builder(builder: (c) => Button('Quiet for an hour', onTap: () => set(c, () => s.quiet(d)))),
    ],
  );
}
