import 'package:flutter/material.dart' hide Page;

import '../core/models.dart';
import '../state.dart';
import '../ui/icons.dart';
import '../ui/parts.dart';
import '../ui/theme.dart';
import 'device.dart';
import 'legal.dart';

class SettingsScreen extends StatelessWidget {
  const SettingsScreen({super.key});

  @override
  Widget build(BuildContext context) {
    final s = Scope.of(context);
    final p = Palette.of(context);
    final e = s.engine;
    final next = SignIcon(Sign.forward, color: p.soft);
    final here = e.place(e.currentPlaceId);
    final trusted = e.devices.values.where((d) => d.known).length;
    final blocked = e.devices.values.where((d) => d.relation == Relation.blocked).length;
    return ListView(
      padding: const EdgeInsets.fromLTRB(24, 32, 24, 32),
      children: [
        const Statement('Settings'),
        const Heading('Sensitivity'),
        Choice(
          options: {for (final v in Sensitivity.values) v: v.label},
          value: e.sensitivity,
          onChanged: s.setSensitivity,
        ),
        const SizedBox(height: 12),
        Text(e.sensitivity.detail, style: Type.body.copyWith(color: p.soft)),
        const Heading('Devices'),
        Line(
          title: 'Trusted',
          detail: trusted == 0 ? 'None' : '$trusted',
          end: next,
          onTap: () => Page.open(context, const _Kept(blocked: false)),
        ),
        Line(
          title: 'Blocked',
          detail: blocked == 0 ? 'None' : '$blocked',
          end: next,
          onTap: () => Page.open(context, const _Kept(blocked: true)),
        ),
        const Heading('Safe places'),
        Text('Home, work. What’s near you there doesn’t count.', style: Type.body.copyWith(color: p.soft)),
        for (final place in e.places.where((x) => x.safe))
          Line(
            title: place.name ?? 'Safe place',
            action: Press(
              label: 'Remove ${place.name}',
              onTap: () => s.setSafe(place, null),
              child: SizedBox.square(
                dimension: 48,
                child: Center(child: SignIcon(Sign.close, color: p.soft, size: 22)),
              ),
            ),
          ),
        if (here == null)
          const Line(title: 'Add this place', detail: 'Start scanning first')
        else if (!here.safe)
          Line(sign: Sign.add, title: 'Add this place', onTap: () => _addPlace(context, s, here)),
        const Heading('Lock'),
        Toggle(
          title: 'App lock',
          detail: 'Fingerprint, face or screen lock',
          on: s.settings.appLock,
          onChanged: (v) async {
            if (v && !await s.native.canAuthenticate()) {
              if (context.mounted) {
                await showPanel<void>(
                  context,
                  title: 'Set a screen lock first',
                  text: 'Your phone has none, so there’s nothing to lock with.',
                  children: [Builder(builder: (c) => Button('Close', onTap: () => Navigator.pop(c)))],
                );
              }
              return;
            }
            await s.setAppLock(v);
          },
        ),
        Toggle(
          title: 'Hide screen contents',
          detail: s.isIos ? 'Covers the app in the app switcher' : 'Blocks screenshots and hides it in recent apps',
          on: s.settings.hideScreen,
          onChanged: s.setHideScreen,
        ),
        const Heading('Emergency number'),
        Line(
          title: s.emergencyNumber,
          detail: s.settings.emergencyNumber == null ? 'Picked by country' : 'Set by you',
          end: next,
          onTap: () => _number(context, s),
        ),
        const Heading('History'),
        Choice(
          options: const {1: '1 day', 7: '7 days', 30: '30 days'},
          value: e.retentionDays,
          onChanged: s.setRetention,
        ),
        const SizedBox(height: 12),
        Text(
          'Encrypted, on this phone only. Older records are deleted. No account, no cloud.',
          style: Type.body.copyWith(color: p.soft),
        ),
        const SizedBox(height: 8),
        Line(
          sign: Sign.share,
          title: 'Export everything',
          detail: s.outbound ?? 'One file, not encrypted. Guard it.',
          onTap: s.exportAll,
        ),
        Line(
          sign: Sign.trash,
          title: 'Erase everything',
          detail: s.eraseProblem,
          color: p.alarm,
          onTap: () async {
            if (await confirmErase(context)) await s.eraseAll();
          },
        ),
        const Heading('Fine print'),
        Line(title: 'What it can’t do', end: next, onTap: () => Page.open(context, const LimitsScreen())),
        Line(title: 'Privacy policy', end: next, onTap: () => Page.open(context, const LegalScreen('privacy'))),
        Line(title: 'Terms of use', end: next, onTap: () => Page.open(context, const LegalScreen('terms'))),
        Line(title: 'Open source licences', end: next, onTap: () => Page.open(context, const LicencesScreen())),
        const SizedBox(height: 24),
        Text('Backsight ${s.info.version}', style: Type.body.copyWith(color: p.soft)),
      ],
    );
  }

  static Future<void> _addPlace(BuildContext context, AppState s, Place place) async {
    final name = TextEditingController(text: 'Home');
    await showPanel<void>(
      context,
      title: 'Add this place',
      text: 'Covers about 250 metres around you.',
      children: [
        Entry(label: 'Name', controller: name, autofocus: true),
        Builder(
          builder: (c) => Button(
            'Add',
            tone: Tone.main,
            onTap: () {
              s.setSafe(place, name.text.trim().isEmpty ? 'Safe place' : name.text.trim());
              Navigator.pop(c);
            },
          ),
        ),
      ],
    );
  }

  static Future<void> _number(BuildContext context, AppState s) async {
    final number = TextEditingController(text: s.emergencyNumber);
    await showPanel<void>(
      context,
      title: 'Emergency number',
      text: 'Check it’s right for where you are.',
      children: [
        Entry(label: 'Number', controller: number, keyboard: TextInputType.phone, autofocus: true),
        Builder(
          builder: (c) => Button(
            'Save',
            tone: Tone.main,
            onTap: () {
              final digits = number.text.replaceAll(RegExp(r'[^\d+]'), '');
              s.setEmergencyNumber(digits.isEmpty ? null : digits);
              Navigator.pop(c);
            },
          ),
        ),
      ],
    );
  }
}

class _Kept extends StatelessWidget {
  const _Kept({required this.blocked});
  final bool blocked;

  @override
  Widget build(BuildContext context) {
    final s = Scope.of(context);
    final list = s.engine.devices.values.where((d) => blocked ? d.relation == Relation.blocked : d.known).toList();
    return Page(
      title: blocked ? 'Blocked' : 'Trusted',
      children: [
        if (list.isEmpty)
          Text(
            blocked
                ? 'Nothing blocked. Open a device and hit Block.'
                : 'Nothing trusted yet. Open a device and tap "I know it".',
            style: Type.body,
          ),
        for (final d in list)
          Line(
            sign: Sign.forKind(d.kind),
            title: d.title,
            detail: switch (d.relation) {
              Relation.mine => 'Yours',
              Relation.friend => 'With you',
              _ => 'Alarm on sight',
            },
            onTap: () => Page.open(context, DeviceScreen(d)),
            end: SignIcon(Sign.forward, color: Palette.of(context).soft),
          ),
      ],
    );
  }
}

Future<bool> confirmErase(BuildContext context) => confirm(
  context,
  title: 'Erase everything?',
  text: 'All devices, places, contacts and settings. There is no copy anywhere.',
  action: 'Erase',
);
