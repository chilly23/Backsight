import 'package:flutter/material.dart' hide Page;

import '../state.dart';
import '../ui/icons.dart';
import '../ui/parts.dart';
import '../ui/theme.dart';
import 'legal.dart';

class WelcomeScreen extends StatefulWidget {
  const WelcomeScreen({super.key});

  @override
  State<WelcomeScreen> createState() => _WelcomeScreenState();
}

class _WelcomeScreenState extends State<WelcomeScreen> {
  bool _second = false;

  @override
  Widget build(BuildContext context) {
    final s = Scope.of(context);
    final p = Palette.of(context);
    return PopScope(
      canPop: !_second,
      onPopInvokedWithResult: (popped, _) {
        if (!popped) setState(() => _second = false);
      },
      child: Scaffold(
        body: SafeArea(
          child: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 640),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Expanded(
                    child: ListView(
                      padding: const EdgeInsets.fromLTRB(24, 40, 24, 24),
                      children: _second ? _disclosure(p) : _intro(context, p),
                    ),
                  ),
                  Padding(
                    padding: const EdgeInsets.fromLTRB(24, 8, 24, 16),
                    child: _second
                        ? Column(
                            crossAxisAlignment: CrossAxisAlignment.stretch,
                            children: [
                              Button(
                                'Agree',
                                tone: Tone.main,
                                tall: true,
                                onTap: () async {
                                  await s.askPermissions();
                                  await s.accept();
                                },
                              ),
                              const SizedBox(height: 12),
                              Button('Not now', onTap: s.accept),
                            ],
                          )
                        : Button(
                            'I accept the terms',
                            tone: Tone.main,
                            tall: true,
                            onTap: () => setState(() => _second = true),
                          ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }

  List<Widget> _intro(BuildContext context, Palette p) => [
    Align(
      alignment: Alignment.centerLeft,
      child: SizedBox.square(dimension: 104, child: CustomPaint(painter: MarkPainter(p.ink, scale: 1))),
    ),
    const SizedBox(height: 32),
    const Statement('Know who’s behind you'),
    const SizedBox(height: 16),
    const Text(
      'Phones, trackers and hotspots give off radio signals. Backsight listens. If the same one keeps turning up wherever you go, you hear about it.',
      style: Type.body,
    ),
    const SizedBox(height: 16),
    const Text(
      'It isn’t proof, and it won’t catch everyone. In danger, call the police first. You must be 18 or over.',
      style: Type.body,
    ),
    const SizedBox(height: 24),
    Line(
      title: 'Terms of use',
      onTap: () => Page.open(context, const LegalScreen('terms')),
      end: SignIcon(Sign.forward, color: p.soft),
    ),
    Line(
      title: 'Privacy policy',
      onTap: () => Page.open(context, const LegalScreen('privacy')),
      end: SignIcon(Sign.forward, color: p.soft),
    ),
  ];

  // Google Play requires this wording before the location prompt.
  List<Widget> _disclosure(Palette p) => const [
    Statement('Your location'),
    SizedBox(height: 16),
    Text(
      'Backsight collects location data to enable repeat-device alerts and sighting records, even when the app is closed or not in use, while scanning is on. It also records Bluetooth and Wi-Fi signals from devices around you.',
      style: Type.body,
    ),
    SizedBox(height: 16),
    Text('This stays on your phone. Press Stop to end it.', style: Type.body),
  ];
}
