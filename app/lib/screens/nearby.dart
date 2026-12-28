import 'dart:async';

import 'package:flutter/material.dart' hide Page, Radio;

import '../core/lan.dart';
import '../core/models.dart';
import '../core/native.dart';
import '../core/report.dart';
import '../state.dart';
import '../ui/icons.dart';
import '../ui/parts.dart';
import '../ui/theme.dart';
import 'device.dart';

enum _View { bluetooth, wifi, network }

class NearbyScreen extends StatefulWidget {
  const NearbyScreen({super.key});

  @override
  State<NearbyScreen> createState() => _NearbyScreenState();
}

class _NearbyScreenState extends State<NearbyScreen> {
  _View _view = _View.bluetooth;

  @override
  Widget build(BuildContext context) {
    final s = Scope.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(24, 32, 0, 12),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const Statement('Nearby'),
              const SizedBox(height: 16),
              Choice(
                options: {_View.bluetooth: 'Bluetooth', if (!s.isIos) _View.wifi: 'Wi-Fi', _View.network: 'My network'},
                value: _view,
                onChanged: (v) => setState(() => _view = v),
              ),
            ],
          ),
        ),
        Expanded(
          child: _view == _View.network
              ? const _Network()
              : _Devices(_view == _View.wifi ? Radio.wifi : Radio.bluetooth),
        ),
      ],
    );
  }
}

class _Devices extends StatelessWidget {
  const _Devices(this.radio);
  final Radio radio;

  @override
  Widget build(BuildContext context) {
    final s = Scope.of(context);
    final p = Palette.of(context);
    final list = s.engine.devices.values.where((d) => d.radio == radio && s.now - d.last < 2 * 60000).toList()
      // By time together. Signal jumps about and would keep moving the rows.
      ..sort((a, b) {
        final byTime = b.sightings.length.compareTo(a.sightings.length);
        return byTime != 0 ? byTime : a.first.compareTo(b.first);
      });
    if (list.isEmpty) {
      return Padding(
        padding: const EdgeInsets.fromLTRB(24, 16, 24, 0),
        child: Text(
          s.running ? 'Nothing yet. First results take a few seconds.' : 'Not scanning. Hit Start on the first tab.',
          style: Type.body,
        ),
      );
    }
    final levels = {for (final f in s.findings) f.device.key: f.level};
    return ListView.builder(
      padding: const EdgeInsets.fromLTRB(24, 4, 24, 24),
      itemCount: list.length,
      itemBuilder: (context, i) {
        final d = list[i];
        final level = levels[d.key] ?? Level.clear;
        final state = switch (d.relation) {
          Relation.mine => 'Yours',
          Relation.friend => 'With you',
          Relation.blocked => 'Blocked',
          Relation.unknown => 'Heard for ${span(d.sightings.length)}',
        };
        return Line(
          key: ValueKey(d.key),
          sign: Sign.forKind(d.kind),
          title: d.title,
          detail: d.kind == Kind.tracker && d.awayFromOwner && !d.known ? '$state, away from its owner' : state,
          color: level.index >= Level.following.index ? p.alarm : null,
          onTap: () => Page.open(context, DeviceScreen(d)),
          end: SignalBars(d.rssi),
        );
      },
    );
  }
}

class SignalBars extends StatelessWidget {
  const SignalBars(this.rssi, {super.key});
  final int rssi;

  @override
  Widget build(BuildContext context) {
    final p = Palette.of(context);
    final level = rssi > -55
        ? 4
        : rssi > -67
        ? 3
        : rssi > -80
        ? 2
        : 1;
    return Semantics(
      label: 'Signal $level of 4',
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.end,
        children: [
          for (var i = 1; i <= 4; i++)
            Container(
              width: 5,
              height: 4.0 + i * 5,
              margin: const EdgeInsets.only(left: 3),
              color: i <= level ? p.ink : p.raised,
            ),
        ],
      ),
    );
  }
}

class _Network extends StatefulWidget {
  const _Network();

  @override
  State<_Network> createState() => _NetworkState();
}

class _NetworkState extends State<_Network> {
  WifiInfo? _wifi;
  final List<Host> _hosts = [];
  StreamSubscription<Host>? _scan;
  bool _starting = false;
  bool _done = false;
  String? _error;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_wifi == null) _load();
  }

  Future<void> _load() async {
    final wifi = await Scope.of(context).native.wifiInfo();
    if (mounted) setState(() => _wifi = wifi);
  }

  Future<void> _start() async {
    setState(() {
      _starting = true;
      _hosts.clear();
      _done = false;
      _error = null;
    });
    // Read again: the phone may have moved to another network since.
    final wifi = await Scope.of(context).native.wifiInfo();
    if (!mounted) return;
    setState(() {
      _starting = false;
      _wifi = wifi;
      if (wifi.vpn) _error = 'Turn off your VPN first. The scan would go through it.';
    });
    if (!wifi.connected || wifi.ip == null || wifi.vpn) return;
    _scan = scanNetwork(wifi).listen(
      (h) => setState(() => _hosts.add(h)),
      onError: (Object _) => setState(() => _error = 'The scan failed. Check that you’re still on this Wi-Fi.'),
      onDone: () => setState(() {
        _scan = null;
        _done = true;
        int last(Host h) => int.parse(h.ip.split('.').last);
        _hosts.sort((a, b) => last(a).compareTo(last(b)));
      }),
    );
  }

  @override
  void dispose() {
    _scan?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final p = Palette.of(context);
    final wifi = _wifi;
    if (wifi == null) return const SizedBox();
    if (!wifi.connected || wifi.ip == null) {
      return Padding(
        padding: const EdgeInsets.fromLTRB(24, 16, 24, 0),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            const Text(
              'You’re not on Wi-Fi. Connect to one to see its address and who else is on it.',
              style: Type.body,
            ),
            const SizedBox(height: 16),
            Button('Check again', onTap: _load),
          ],
        ),
      );
    }
    return ListView(
      padding: const EdgeInsets.fromLTRB(24, 8, 24, 24),
      children: [
        Text(wifi.ssid ?? 'This Wi-Fi network', style: Type.heading),
        const SizedBox(height: 8),
        _pair(p, 'Your IP address', wifi.ip!),
        if (wifi.gateway != null) _pair(p, 'Router', wifi.gateway!),
        if (wifi.dns.isNotEmpty) _pair(p, 'DNS', wifi.dns.join('\n')),
        if (wifi.bssid != null) _pair(p, 'Access point', wifi.bssid!.toUpperCase()),
        if (wifi.linkMbps != null) _pair(p, 'Link speed', '${wifi.linkMbps} Mbps'),
        const SizedBox(height: 16),
        Button(
          _starting || _scan != null
              ? 'Scanning'
              : _done
              ? 'Scan again'
              : 'Show who’s on it',
          onTap: _starting || _scan != null ? null : _start,
        ),
        const SizedBox(height: 8),
        Text('Only scan networks you own or have permission to scan.', style: Type.body.copyWith(color: p.soft)),
        if (_error != null)
          Padding(
            padding: const EdgeInsets.only(top: 16),
            child: Text(_error!, style: Type.body.copyWith(color: p.alarm)),
          ),
        if (_done && _error == null)
          Heading(_hosts.isEmpty ? 'Nobody answered' : '${count(_hosts.length, 'device')} answered')
        else
          const SizedBox(height: 16),
        if (_done && _hosts.isEmpty && _error == null)
          const Text('Some networks keep devices apart, and phones often ignore this.', style: Type.body),
        for (final h in _hosts) Line(sign: _sign(h.what), title: h.ip, detail: h.what),
      ],
    );
  }

  static Sign _sign(String what) => switch (what) {
    'Router' => Sign.router,
    'Computer' => Sign.computer,
    'TV or speaker' => Sign.tv,
    'iPhone or iPad' => Sign.phone,
    _ => Sign.wifi,
  };

  Widget _pair(Palette p, String name, String value) => MergeSemantics(
    child: Padding(
      padding: const EdgeInsets.symmetric(vertical: 6),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Expanded(
            flex: 2,
            child: Text(name, style: Type.body.copyWith(color: p.soft)),
          ),
          const SizedBox(width: 16),
          Expanded(flex: 3, child: Text(value, style: Type.body)),
        ],
      ),
    ),
  );
}
