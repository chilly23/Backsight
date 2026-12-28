import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart' hide Page;
import 'package:flutter/services.dart';

import 'core/models.dart';
import 'screens/device.dart';
import 'screens/nearby.dart';
import 'screens/now.dart';
import 'screens/settings.dart';
import 'screens/sos.dart';
import 'screens/welcome.dart';
import 'state.dart';
import 'ui/icons.dart';
import 'ui/parts.dart';
import 'ui/theme.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  LicenseRegistry.addLicense(() async* {
    yield LicenseEntryWithLineBreaks(['Schibsted Grotesk'], await rootBundle.loadString('assets/fonts/OFL.txt'));
  });
  runApp(BacksightApp(state: AppState()..load()));
}

class BacksightApp extends StatelessWidget {
  const BacksightApp({super.key, required this.state});
  final AppState state;

  @override
  Widget build(BuildContext context) => Scope(
    state: state,
    child: MaterialApp(
      title: 'Backsight',
      debugShowCheckedModeBanner: false,
      theme: buildTheme(Brightness.light),
      darkTheme: buildTheme(Brightness.dark),
      builder: (context, child) {
        final dark = Theme.of(context).brightness == Brightness.dark;
        final s = Scope.of(context);
        return AnnotatedRegion<SystemUiOverlayStyle>(
          value: (dark ? SystemUiOverlayStyle.light : SystemUiOverlayStyle.dark).copyWith(
            statusBarColor: Colors.transparent,
            systemNavigationBarColor: Colors.transparent,
          ),
          // Over the navigator, so that open screens are covered too.
          child: Stack(
            children: [
              ExcludeSemantics(
                excluding: s.phase == Phase.locked,
                child: ExcludeFocus(excluding: s.phase == Phase.locked, child: child!),
              ),
              if (s.phase == Phase.locked) const Positioned.fill(child: _Locked()),
            ],
          ),
        );
      },
      home: const _Home(),
    ),
  );
}

class _Home extends StatelessWidget {
  const _Home();

  @override
  Widget build(BuildContext context) => switch (Scope.of(context).phase) {
    Phase.loading => const Scaffold(),
    Phase.damaged => const _Damaged(),
    Phase.welcome => const WelcomeScreen(),
    Phase.locked || Phase.ready => const Shell(),
  };
}

class Shell extends StatefulWidget {
  const Shell({super.key});

  @override
  State<Shell> createState() => _ShellState();
}

class _ShellState extends State<Shell> {
  int _tab = 0;

  static const _tabs = [(Sign.now, 'Now'), (Sign.nearby, 'Nearby'), (Sign.sos, 'SOS'), (Sign.settings, 'Settings')];

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final s = Scope.of(context);
    final id = s.toOpen;
    if (id == null || s.phase != Phase.ready) return;
    s.toOpen = null;
    final Device? d = s.engine.devices[id];
    if (d == null) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      Navigator.of(context).popUntil((r) => r.isFirst);
      Page.open(context, DeviceScreen(d));
    });
  }

  @override
  Widget build(BuildContext context) {
    final p = Palette.of(context);
    return PopScope(
      canPop: _tab == 0,
      onPopInvokedWithResult: (popped, _) {
        if (!popped) setState(() => _tab = 0);
      },
      child: Scaffold(
        body: SafeArea(
          child: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 640),
              child: Column(
                children: [
                  Expanded(
                    child: switch (_tab) {
                      0 => const NowScreen(),
                      1 => const NearbyScreen(),
                      2 => const SosScreen(),
                      _ => const SettingsScreen(),
                    },
                  ),
                  DecoratedBox(
                    decoration: BoxDecoration(
                      border: Border(top: BorderSide(color: p.line)),
                    ),
                    child: Row(
                      children: [
                        for (final (i, t) in _tabs.indexed)
                          Expanded(
                            child: Press(
                              onTap: () => setState(() => _tab = i),
                              selected: i == _tab,
                              label: t.$2,
                              child: Padding(
                                padding: const EdgeInsets.symmetric(vertical: 10),
                                child: Column(
                                  children: [
                                    SignIcon(t.$1, color: i == _tab ? p.ink : p.soft),
                                    const SizedBox(height: 4),
                                    MediaQuery.withClampedTextScaling(
                                      maxScaleFactor: 1.1,
                                      child: Text(
                                        t.$2,
                                        maxLines: 1,
                                        style: (i == _tab ? Type.strong : Type.body).copyWith(
                                          fontSize: 16,
                                          color: i == _tab ? p.ink : p.soft,
                                        ),
                                      ),
                                    ),
                                  ],
                                ),
                              ),
                            ),
                          ),
                      ],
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
}

class _Locked extends StatefulWidget {
  const _Locked();

  @override
  State<_Locked> createState() => _LockedState();
}

class _LockedState extends State<_Locked> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) Scope.of(context).unlock();
    });
  }

  @override
  Widget build(BuildContext context) {
    final s = Scope.of(context);
    final p = Palette.of(context);
    return Scaffold(
      body: SafeArea(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: CustomScrollView(
            slivers: [
              SliverFillRemaining(
                hasScrollBody: false,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Expanded(
                      child: Center(
                        child: SizedBox.square(
                          dimension: 120,
                          child: CustomPaint(painter: MarkPainter(p.ink, scale: 1)),
                        ),
                      ),
                    ),
                    for (final problem in [s.lockProblem, s.outbound].nonNulls)
                      Padding(
                        padding: const EdgeInsets.only(bottom: 16),
                        child: Text(problem, style: Type.body.copyWith(color: p.alarm)),
                      ),
                    if (s.lockProblem == null)
                      Button('Unlock', tone: Tone.main, tall: true, onTap: s.unlock)
                    else
                      Button('Set a screen lock', tone: Tone.main, onTap: () => s.native.openSettings('security')),
                    const SizedBox(height: 12),
                    Button('Call ${s.emergencyNumber}', sign: Sign.phone, onTap: () => s.call(s.emergencyNumber)),
                    const SizedBox(height: 12),
                    Button(s.siren ? 'Kill the siren' : 'Siren', sign: Sign.siren, onTap: () => s.setSiren(!s.siren)),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Damaged extends StatelessWidget {
  const _Damaged();

  @override
  Widget build(BuildContext context) {
    final s = Scope.of(context);
    return Scaffold(
      body: SafeArea(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              const Spacer(),
              const Statement('Your records won’t open'),
              const SizedBox(height: 12),
              const Text(
                'The file is damaged or its key is gone. Nothing has been deleted. Restart the phone and try once more. If that fails, erase and start over.',
                style: Type.body,
              ),
              const Spacer(),
              Button('Try again', tone: Tone.main, onTap: s.load),
              const SizedBox(height: 12),
              Button(
                'Erase and start over',
                tone: Tone.alarm,
                onTap: () async {
                  if (await confirmErase(context)) await s.eraseAll();
                },
              ),
              if (s.eraseProblem != null)
                Padding(
                  padding: const EdgeInsets.only(top: 12),
                  child: Text(s.eraseProblem!, style: Type.body.copyWith(color: Palette.of(context).alarm)),
                ),
            ],
          ),
        ),
      ),
    );
  }
}
