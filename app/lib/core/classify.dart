import 'models.dart';

/// What an advertisement says about the thing that sent it.
class Traits {
  const Traits(this.kind, {this.maker, this.awayFromOwner = false, required this.signature});
  final Kind kind;
  final String? maker;
  final bool awayFromOwner;

  /// The parts of the advertisement that survive an address change.
  final String signature;
}

const _makers = {
  0x004c: 'Apple',
  0x0075: 'Samsung',
  0x00e0: 'Google',
  0x0006: 'Microsoft',
  0x0087: 'Garmin',
  0x009e: 'Bose',
  0x012d: 'Sony',
  0x0157: 'Huami',
  0x027d: 'Huawei',
  0x038f: 'Xiaomi',
  0x0057: 'JBL',
  0x072f: 'OnePlus',
  0x079a: 'Oppo',
  0x0837: 'Vivo',
  0x08a4: 'Realme',
};

final _named = <(RegExp, Kind)>[
  (
    RegExp(
      r'buds|airpods|headphone|earphone|headset|\bwh-|\bwf-|jbl|bose|soundcore|speaker|airdopes',
      caseSensitive: false,
    ),
    Kind.audio,
  ),
  (RegExp(r'watch|\bband\b|fitbit|garmin|forerunner|fenix|amazfit|whoop', caseSensitive: false), Kind.watch),
  (RegExp(r'\btv\b|\[tv\]|bravia|roku|fire ?stick|chromecast', caseSensitive: false), Kind.tv),
  (
    RegExp(
      r'dash ?cam|70mai|viofo|ddpai|obd|carplay|android ?auto|\bbmw\b|\baudi\b|tesla|toyota|hyundai|\bkia\b|mahindra|\bmyvw',
      caseSensitive: false,
    ),
    Kind.car,
  ),
  (RegExp(r'macbook|laptop|desktop-|thinkpad|\bpc\b|surface', caseSensitive: false), Kind.computer),
  (
    RegExp(
      r'iphone|ipad|galaxy|pixel|redmi|oneplus|\bpoco\b|realme|\bvivo\b|\boppo\b|xperia|nothing phone|moto ',
      caseSensitive: false,
    ),
    Kind.phone,
  ),
];

Kind? _kindFromName(String? name) {
  if (name == null) return null;
  for (final (pattern, kind) in _named) {
    if (pattern.hasMatch(name)) return kind;
  }
  return null;
}

List<int> _bytes(String? hex) {
  if (hex == null || hex.length.isOdd) return const [];
  final out = <int>[];
  for (var i = 0; i < hex.length; i += 2) {
    final b = int.tryParse(hex.substring(i, i + 2), radix: 16);
    if (b == null) return const [];
    out.add(b);
  }
  return out;
}

/// Splits Apple's payload into its type and body pairs. Stops at the first
/// malformed one, because anybody can broadcast this.
Map<int, List<int>> _appleParts(List<int> bytes) {
  final parts = <int, List<int>>{};
  var i = 0;
  while (i + 2 <= bytes.length) {
    final end = i + 2 + bytes[i + 1];
    if (end > bytes.length) break;
    parts[bytes[i]] = bytes.sublist(i + 2, end);
    i = end;
  }
  return parts;
}

Traits classifyBluetooth({
  String? name,
  int? company,
  String? mfr,
  List<String> services = const [],
  Map<String, String> serviceData = const {},
  int? tx,
}) {
  final uuids = {...services, ...serviceData.keys};
  final apple = company == 0x004c ? _appleParts(_bytes(mfr)) : const <int, List<int>>{};
  final shape = [
    company ?? '-',
    (apple.keys.toList()..sort()).join('.'),
    (uuids.toList()..sort()).join('.'),
    tx ?? '-',
    name ?? '',
  ].join('|');
  Traits make(Kind kind, [String? maker, bool away = false]) =>
      Traits(kind, maker: maker ?? _makers[company], awayFromOwner: away, signature: shape);

  final findMy = apple[0x12];
  if (findMy != null && findMy.isNotEmpty) {
    final type = (findMy[0] >> 4) & 3;
    final away = findMy.length >= 0x19;
    // Type 0 is an Apple phone, tablet or computer that is offline.
    if (type == 0) return make(Kind.phone, 'Apple', away);
    if (type == 3) return make(Kind.audio, 'Apple', away);
    return make(Kind.tracker, type == 1 ? 'AirTag' : 'Find My', away);
  }
  final smartTag = _bytes(serviceData['fd5a']);
  if (uuids.contains('fd5a')) {
    final state = smartTag.isEmpty ? 0 : smartTag[0] & 7;
    return make(Kind.tracker, 'Samsung', state >= 1 && state <= 3);
  }
  if (uuids.contains('feed') || uuids.contains('feec')) return make(Kind.tracker, 'Tile');
  if (uuids.contains('fe33') || uuids.contains('fe65')) return make(Kind.tracker, 'Chipolo');
  final findHub = _bytes(serviceData['feaa']);
  if (findHub.isNotEmpty && (findHub[0] == 0x40 || findHub[0] == 0x41)) {
    return make(Kind.tracker, 'Google Find Hub', findHub[0] == 0x41);
  }
  if (uuids.contains('fcb2')) {
    final body = _bytes(serviceData['fcb2']);
    return make(Kind.tracker, null, body.length > 1 && body[1] & 1 == 0);
  }

  final byName = _kindFromName(name);
  if (byName != null) return make(byName);
  if (apple.containsKey(0x07)) return make(Kind.audio);
  if (apple.containsKey(0x02)) return make(Kind.other);
  if (apple.containsKey(0x10) || apple.containsKey(0x0c) || apple.containsKey(0x0f)) {
    return make(Kind.phone);
  }
  if (uuids.contains('180d')) return make(Kind.watch);
  if (uuids.contains('fcf1') || uuids.contains('fef3') || uuids.contains('fd6f')) {
    return make(Kind.phone, _makers[company] ?? 'Android');
  }
  if (uuids.contains('fe2c')) return make(Kind.audio);
  if (company == 0x0006) return make(Kind.computer);
  if (company == 0x0075) return make(Kind.phone);
  return make(Kind.other);
}

final _hotspotName = RegExp(
  r"iphone|ipad|android|galaxy|pixel|redmi|oneplus|\bpoco\b|realme|\bvivo\b|\boppo\b|hotspot|^direct-|['’]s ",
  caseSensitive: false,
);

Kind classifyWifi(String ssid) {
  final byName = _kindFromName(ssid);
  if (byName == Kind.car) return Kind.car;
  if (_hotspotName.hasMatch(ssid)) return Kind.hotspot;
  return Kind.accessPoint;
}

/// Whether a Bluetooth address is of a kind that is replaced every few
/// minutes. Older Android versions do not say, so the top bits decide.
bool addressIsTemporary(String id, String addrType) {
  switch (addrType) {
    case 'resolvable' || 'nonresolvable':
      return true;
    case 'public' || 'static':
      return false;
  }
  final top = int.tryParse(id.split(':').first, radix: 16);
  // iOS gives its own identifier instead of an address.
  if (top == null || !id.contains(':')) return true;
  return top >> 6 == 1;
}
