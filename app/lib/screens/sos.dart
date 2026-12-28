import 'package:flutter/material.dart' hide Page;

import '../core/models.dart';
import '../core/report.dart';
import '../state.dart';
import '../ui/icons.dart';
import '../ui/parts.dart';
import '../ui/theme.dart';
import 'legal.dart';

class SosScreen extends StatelessWidget {
  const SosScreen({super.key});

  @override
  Widget build(BuildContext context) => ListView(
    padding: const EdgeInsets.fromLTRB(24, 32, 24, 32),
    children: [const Statement('Get out, get help'), const SizedBox(height: 12), ..._items(context)],
  );

  static List<Widget> _items(BuildContext context) {
    final s = Scope.of(context);
    final p = Palette.of(context);
    final contacts = s.settings.contacts;
    return [
      const Text('Don’t go home. Go where there are people and staff.', style: Type.body),
      const SizedBox(height: 28),
      Button(
        'Call ${s.emergencyNumber}',
        tone: Tone.alarm,
        tall: true,
        sign: Sign.phone,
        onTap: () => s.call(s.emergencyNumber),
      ),
      if (s.outbound != null)
        Padding(
          padding: const EdgeInsets.only(top: 12),
          child: Text(s.outbound!, style: Type.body.copyWith(color: p.alarm)),
        ),
      const SizedBox(height: 12),
      Button(
        s.siren ? 'Kill the siren' : 'Siren',
        tone: s.siren ? Tone.main : Tone.plain,
        tall: true,
        sign: Sign.siren,
        onTap: () => s.setSiren(!s.siren),
      ),
      const SizedBox(height: 12),
      Button(
        s.locating ? 'Getting your position' : 'Text my position',
        tall: true,
        sign: Sign.message,
        onTap: contacts.isEmpty ? () => _add(context, s) : s.textPosition,
      ),
      const SizedBox(height: 12),
      Text(
        contacts.isEmpty
            ? 'Add a contact first.'
            : s.positionIsFresh
            ? 'Sends your position from ${when(s.lastFix!.t, s.now)}. You press send.'
            : 'Gets your position first. You press send.',
        style: Type.body.copyWith(color: p.soft),
      ),
      const Heading('Your people'),
      for (final c in contacts)
        Line(
          sign: Sign.person,
          title: c.name,
          detail: c.number,
          onTap: () => s.call(c.number),
          action: Press(
            label: 'Remove ${c.name}',
            onTap: () async {
              if (await confirm(
                context,
                title: 'Remove ${c.name}?',
                text: 'They won’t get your texts.',
                action: 'Remove',
              )) {
                s.setContacts([
                  for (final o in contacts)
                    if (!identical(o, c)) o,
                ]);
              }
            },
            child: SizedBox.square(
              dimension: 48,
              child: Center(child: SignIcon(Sign.close, color: p.soft, size: 22)),
            ),
          ),
        ),
      Line(sign: Sign.add, title: 'Add a contact', onTap: () => _add(context, s)),
      const Heading('Know the drill'),
      Line(
        sign: Sign.nearby,
        title: 'If you’re being followed',
        onTap: () => Page.open(context, const LegalScreen('safety')),
        end: SignIcon(Sign.forward, color: p.soft),
      ),
    ];
  }

  static Future<void> _add(BuildContext context, AppState s) async {
    final contact = await showPanel<Contact>(
      context,
      title: 'Add a contact',
      text: 'Someone who picks up.',
      children: const [_ContactForm()],
    );
    if (contact != null) s.setContacts([...s.settings.contacts, contact]);
  }
}

/// The same, reached from an alert.
class SosPage extends StatelessWidget {
  const SosPage({super.key});

  @override
  Widget build(BuildContext context) => Page(title: 'Get out, get help', children: SosScreen._items(context));
}

class _ContactForm extends StatefulWidget {
  const _ContactForm();

  @override
  State<_ContactForm> createState() => _ContactFormState();
}

class _ContactFormState extends State<_ContactForm> {
  final _name = TextEditingController();
  final _number = TextEditingController();

  @override
  void dispose() {
    _name.dispose();
    _number.dispose();
    super.dispose();
  }

  bool get _valid => _name.text.trim().isNotEmpty && RegExp(r'^\+?[\d\s()-]{3,20}$').hasMatch(_number.text.trim());

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Entry(label: 'Name', controller: _name, autofocus: true, onChanged: (_) => setState(() {})),
      const SizedBox(height: 16),
      Entry(
        label: 'Phone number',
        controller: _number,
        keyboard: TextInputType.phone,
        onChanged: (_) => setState(() {}),
      ),
      const SizedBox(height: 24),
      Button(
        'Add',
        tone: Tone.main,
        onTap: _valid
            ? () => Navigator.pop(context, Contact(_name.text.trim(), _number.text.replaceAll(RegExp(r'[^\d+]'), '')))
            : null,
      ),
    ],
  );
}
