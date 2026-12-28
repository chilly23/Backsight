import 'dart:async';
import 'dart:io';

import 'native.dart';

class Host {
  const Host(this.ip, this.what);
  final String ip;
  final String what;
}

List<int>? _octets(String ip) {
  final parts = ip.split('.').map(int.tryParse).toList();
  if (parts.length != 4 || parts.any((p) => p == null || p < 0 || p > 255)) return null;
  return parts.cast<int>();
}

bool isPrivateAddress(String ip) {
  final o = _octets(ip);
  if (o == null) return false;
  return o[0] == 10 || o[0] == 172 && o[1] >= 16 && o[1] <= 31 || o[0] == 192 && o[1] == 168;
}

/// The addresses worth trying: the user's own subnet, never more than 254 of
/// them and never anything on the internet.
List<String> addressesAround(String ip, int? prefix) {
  final o = _octets(ip);
  if (o == null || !isPrivateAddress(ip)) return const [];
  final bits = (prefix ?? 24).clamp(24, 30);
  final size = 1 << (32 - bits);
  final base = o[3] - o[3] % size;
  return [for (var i = 1; i < size - 1; i++) '${o[0]}.${o[1]}.${o[2]}.${base + i}'];
}

const _ports = {62078: 'iPhone or iPad', 445: 'Computer', 8009: 'TV or speaker', 80: null, 443: null};

/// Knocks on a few common ports. A refusal still proves something is there.
Stream<Host> scanNetwork(WifiInfo wifi) {
  final own = wifi.ip;
  final out = StreamController<Host>();
  if (own == null) {
    out.close();
    return out.stream;
  }
  final queue = addressesAround(own, wifi.prefix)..remove(own);
  var cancelled = false;
  out.onCancel = () => cancelled = true;

  Future<(bool, String?)> knock(String ip, int port, String? hint) async {
    try {
      final s = await Socket.connect(ip, port, sourceAddress: own, timeout: const Duration(milliseconds: 700));
      s.destroy();
      return (true, hint);
    } on SocketException catch (e) {
      // ECONNREFUSED on Linux and on Darwin.
      final code = e.osError?.errorCode;
      return (code == 111 || code == 61, null);
    }
  }

  Future<void> worker() async {
    while (queue.isNotEmpty && !cancelled) {
      final ip = queue.removeAt(0);
      final answers = await Future.wait([for (final p in _ports.entries) knock(ip, p.key, p.value)]);
      if (cancelled || !answers.any((a) => a.$1)) continue;
      final hint = answers.map((a) => a.$2).whereType<String>().firstOrNull;
      out.add(Host(ip, ip == wifi.gateway ? 'Router' : hint ?? 'Device'));
    }
  }

  out.onListen = () async {
    try {
      await Future.wait([for (var i = 0; i < 24; i++) worker()]);
    } catch (e, s) {
      if (!cancelled) out.addError(e, s);
    }
    await out.close();
  };
  return out.stream;
}
