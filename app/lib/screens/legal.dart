import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart' hide Page;
import 'package:flutter/services.dart';

import '../state.dart';
import '../ui/parts.dart';
import '../ui/theme.dart';

/// Shows one of the texts in assets/legal.
class LegalScreen extends StatelessWidget {
  const LegalScreen(this.name, {super.key});
  final String name;

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: rootBundle.loadString('assets/legal/$name.md'),
    builder: (context, text) {
      if (!text.hasData) return const Page(children: []);
      final lines = text.data!.replaceAll("'", '’').split(RegExp(r'\r?\n')).where((l) => l.trim().isNotEmpty).toList();
      final title = lines.first.startsWith('# ') ? lines.removeAt(0).substring(2) : null;
      return Page(
        title: title,
        children: [
          SelectionArea(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (final l in lines)
                  if (l.startsWith('## '))
                    Heading(l.substring(3))
                  else if (l.startsWith('- '))
                    Padding(
                      padding: const EdgeInsets.only(bottom: 10),
                      child: Row(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          SizedBox(
                            width: 20,
                            child: Text('•', style: Type.body.copyWith(color: Palette.of(context).soft)),
                          ),
                          Expanded(child: Text(l.substring(2), style: Type.body)),
                        ],
                      ),
                    )
                  else
                    Padding(
                      padding: const EdgeInsets.only(bottom: 12),
                      child: Text(l, style: Type.body),
                    ),
              ],
            ),
          ),
        ],
      );
    },
  );
}

class LimitsScreen extends StatelessWidget {
  const LimitsScreen({super.key});

  @override
  Widget build(BuildContext context) {
    final ios = Scope.of(context).isIos;
    return Page(
      title: 'What it can’t do',
      children: [
        for (final t in [
          'It hears radios, not people. A tail with Bluetooth and Wi-Fi switched off is invisible.',
          'Phones swap their radio address every few minutes. Backsight joins them up when the match is clean. Sometimes it loses one.',
          'Someone on your bus looks the same as a tail. An alarm means look. It isn’t proof.',
          'It can’t tell you who owns a device.',
          'It can’t shut down someone else’s phone. Nothing legal can.',
          if (ios) 'iPhone won’t let apps scan Wi-Fi or see AirTags, and it pauses scanning in the background. Keep iPhone’s own tracking alerts on.',
          if (!ios) 'It can’t restart itself when the phone reboots. Open it and hit Start.',
        ])
          Padding(
            padding: const EdgeInsets.only(bottom: 16),
            child: Text(t, style: Type.body),
          ),
      ],
    );
  }
}

class LicencesScreen extends StatelessWidget {
  const LicencesScreen({super.key});

  static Future<Map<String, String>>? _all;
  static Future<Map<String, String>> _load() async {
    final out = <String, List<String>>{};
    await for (final l in LicenseRegistry.licenses) {
      final text = l.paragraphs.map((p) => p.text).join('\n\n');
      for (final name in l.packages) {
        (out[name] ??= []).add(text);
      }
    }
    return {
      for (final k in out.keys.toList()..sort((a, b) => a.toLowerCase().compareTo(b.toLowerCase())))
        k: out[k]!.join('\n\n'),
    };
  }

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: _all ??= _load(),
    builder: (context, all) => Page(
      title: 'Open source licences',
      children: [
        for (final e in (all.data ?? const <String, String>{}).entries)
          Line(
            title: e.key,
            onTap: () => Page.open(
              context,
              Page(
                title: e.key,
                children: [Text(e.value, style: Type.body)],
              ),
            ),
          ),
      ],
    ),
  );
}
