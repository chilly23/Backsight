import 'package:flutter/material.dart' hide Page, Radio;

import '../core/models.dart';
import '../core/report.dart';
import '../state.dart';
import '../ui/alongside.dart';
import '../ui/icons.dart';
import '../ui/parts.dart';
import '../ui/theme.dart';
import 'find.dart';
import 'now.dart';
import 'sos.dart';

class DeviceScreen extends StatelessWidget {
  const DeviceScreen(this.device, {super.key});
  final Device device;

  @override
  Widget build(BuildContext context) {
    final s = Scope.of(context);
    final p = Palette.of(context);
    final d = device;
    final f = s.engine.judge(d, s.now);
    final here = s.now - d.last < 60000;
    final alarm = f.level.index >= Level.following.index;
    final hasTrail = Trail.pathFor(s.engine, d).length > 1;

    final verdict = switch ((d.relation, f.level)) {
      (Relation.mine, _) => 'Yours. No alarms.',
      (Relation.friend, _) => 'With you. No alarms.',
      (Relation.blocked, _) => here ? 'Blocked, and near you now.' : 'Blocked. Alarm goes off the moment it’s near.',
      (_, Level.following) => 'Moving with you: ${evidence(f)}.',
      (_, Level.watch) => 'Sticking with you: ${evidence(f)}. Too early to call.',
      _ => 'Not following you.',
    };

    return Page(
      title: d.title,
      children: [
        Text(verdict, style: Type.body.copyWith(color: alarm ? p.alarm : p.ink)),
        const SizedBox(height: 24),
        if (d.relation == Relation.blocked)
          Button('Unblock', onTap: () => s.setRelation(d, Relation.unknown))
        else if (d.known)
          Button('Stop trusting it', onTap: () => s.setRelation(d, Relation.unknown))
        else
          Pair(
            Button(
              'Block',
              sign: Sign.block,
              tone: alarm ? Tone.alarm : Tone.plain,
              onTap: () => _block(context, s, d),
            ),
            Button('I know it', sign: Sign.person, onTap: () => showKnown(context, d)),
          ),
        if (alarm) ...[
          const SizedBox(height: 12),
          Button('Get help', sign: Sign.sos, onTap: () => Page.open(context, const SosPage())),
        ],
        const SizedBox(height: 32),
        if (hasTrail) ...[
          Trail(engine: s.engine, device: d),
          const SizedBox(height: 12),
          Text('Heavy line: it was with you. Dot: where you are.', style: Type.body.copyWith(color: p.soft)),
          const SizedBox(height: 16),
        ],
        Line(
          sign: Sign.now,
          title: 'Find it',
          detail: here ? 'Signal gets stronger as you close in' : 'Out of range since ${when(d.last, s.now)}',
          onTap: () => Page.open(context, FindScreen(d)),
          end: SignIcon(Sign.forward, color: p.soft),
        ),
        Line(
          sign: Sign.share,
          title: 'Send the evidence',
          detail: 'Times, places and signal, as text',
          onTap: () => s.sendReport(d),
        ),
        if (s.outbound != null) Text(s.outbound!, style: Type.body.copyWith(color: p.alarm)),
        Line(sign: Sign.pencil, title: 'Rename', onTap: () => _rename(context, s, d)),
        Line(
          sign: Sign.trash,
          title: 'Delete its history',
          onTap: () async {
            final yes = await confirm(
              context,
              title: 'Delete this device?',
              text: 'Every sighting goes. If you need evidence, send it to yourself first.',
              action: 'Delete',
            );
            if (!yes || !context.mounted) return;
            Navigator.pop(context);
            s.forget(d);
          },
        ),
        const Heading('Details'),
        _Fact('Type', d.kind.label),
        if (d.maker != null) _Fact('Made by or for', d.maker!),
        if (d.kind == Kind.tracker) _Fact('Its owner', d.awayFromOwner ? 'Not with it' : 'Nearby, or it isn’t saying'),
        _Fact('Radio', d.radio == Radio.wifi ? _wifi(d) : 'Bluetooth'),
        if (d.security != null) _Fact('Security', d.security!),
        _Fact('Address', s.isIos ? 'Hidden by iPhone' : d.radioId.toUpperCase()),
        if (d.addressChanges > 0) _Fact('Address changes', '${d.addressChanges}, joined by matching signals'),
        _Fact('First heard', when(d.first, s.now)),
        _Fact('Last heard', here ? 'Now' : when(d.last, s.now)),
        _Fact('Signal', '${d.rssi} dBm'),
        _Fact('Minutes heard', '${d.sightings.length}'),
      ],
    );
  }

  static String _wifi(Device d) {
    final f = d.channelFreq;
    if (f == null) return 'Wi-Fi';
    return 'Wi-Fi, ${f < 3000
        ? '2.4'
        : f < 5925
        ? '5'
        : '6'} GHz';
  }

  static Future<void> _block(BuildContext context, AppState s, Device d) async {
    final yes = await confirm(
      context,
      title: 'Block it?',
      text: 'The alarm goes off the moment it’s near you. No waiting, no thresholds. No app can shut down someone else’s phone, and jamming is illegal.',
      action: 'Block',
    );
    if (yes) s.setRelation(d, Relation.blocked);
  }

  static Future<void> _rename(BuildContext context, AppState s, Device d) async {
    final text = TextEditingController(text: d.label ?? d.name ?? '');
    await showPanel<void>(
      context,
      title: 'Rename',
      children: [
        Entry(label: 'Name', controller: text, autofocus: true),
        Builder(
          builder: (c) => Button(
            'Save',
            tone: Tone.main,
            onTap: () {
              s.rename(d, text.text);
              Navigator.pop(c);
            },
          ),
        ),
      ],
    );
  }
}

class _Fact extends StatelessWidget {
  const _Fact(this.name, this.value);
  final String name;
  final String value;

  @override
  Widget build(BuildContext context) => MergeSemantics(
    child: Padding(
      padding: const EdgeInsets.symmetric(vertical: 8),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Expanded(
            flex: 2,
            child: Text(name, style: Type.body.copyWith(color: Palette.of(context).soft)),
          ),
          const SizedBox(width: 16),
          Expanded(flex: 3, child: Text(value, style: Type.body)),
        ],
      ),
    ),
  );
}
