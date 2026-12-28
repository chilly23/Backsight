import 'dart:math' as math;

enum Kind {
  phone('Phone'),
  tracker('Tracker'),
  audio('Headphones'),
  watch('Watch'),
  computer('Computer'),
  tv('TV'),
  car('Car or dashcam'),
  hotspot('Hotspot'),
  accessPoint('Wi-Fi network'),
  other('Bluetooth device');

  const Kind(this.label);
  final String label;
}

enum Radio { bluetooth, wifi }

enum Relation { unknown, mine, friend, blocked }

enum Level { clear, watch, following, blocked }

enum Sensitivity {
  low('Low', 'Fewer alarms. Waits 35 minutes and 4 places.', 35, 4, 2000),
  balanced('Balanced', 'Waits 20 minutes and 3 places.', 20, 3, 800),
  high('High', 'More false alarms. Waits 10 minutes and 2 places.', 10, 2, 400);

  const Sensitivity(this.label, this.detail, this.minutes, this.places, this.spread);
  final String label;
  final String detail;
  final int minutes;
  final int places;

  /// Metres between the two furthest places.
  final int spread;
}

/// One minute in which a device was heard.
class Sighting {
  Sighting(this.t, this.rssi, this.place);

  final int t;
  int rssi;
  int place;

  List<Object> toJson() => [t, rssi, place];

  static Sighting fromJson(List<dynamic> j) => Sighting(j[0] as int, j[1] as int, j[2] as int);
}

/// An area about 250 m across. Known by position, or by the Wi-Fi networks
/// around it when there is no usable position.
class Place {
  Place(this.id, {this.lat, this.lon, Set<String>? networks, this.safe = false, this.name, required this.last})
    : networks = networks ?? {};

  final int id;
  double? lat;
  double? lon;
  final Set<String> networks;
  bool safe;
  String? name;
  int last;

  bool get located => lat != null && lon != null;

  Map<String, Object?> toJson() => {
    'id': id,
    'lat': lat,
    'lon': lon,
    'net': networks.toList(),
    'safe': safe,
    'name': name,
    'last': last,
  };

  static Place fromJson(Map<String, dynamic> j) => Place(
    j['id'] as int,
    lat: (j['lat'] as num?)?.toDouble(),
    lon: (j['lon'] as num?)?.toDouble(),
    networks: (j['net'] as List).cast<String>().toSet(),
    safe: j['safe'] as bool,
    name: j['name'] as String?,
    last: j['last'] as int,
  );
}

class Fix {
  const Fix(this.t, this.lat, this.lon, this.acc);

  final int t;
  final double lat;
  final double lon;
  final double acc;

  List<Object> toJson() => [t, lat, lon, acc];

  static Fix fromJson(List<dynamic> j) =>
      Fix(j[0] as int, (j[1] as num).toDouble(), (j[2] as num).toDouble(), (j[3] as num).toDouble());
}

class Device {
  Device({
    required this.key,
    required this.radioId,
    required this.radio,
    required this.first,
    required this.addressSince,
  }) : last = first;

  /// Stays the same when the radio address is replaced.
  final String key;
  String radioId;
  final Radio radio;
  int first;
  int last;

  /// The record that took this one over when their addresses were joined.
  Device? joinedTo;

  Kind kind = Kind.other;
  String? maker;
  String? name;
  String? label;
  String signature = '';
  bool changesAddress = false;
  bool awayFromOwner = false;
  int addressSince;
  int addressChanges = 0;
  int rssi = -100;
  int? channelFreq;
  String? security;

  Relation relation = Relation.unknown;
  int quietUntil = 0;
  int alertedAt = 0;
  final List<Sighting> sightings = [];

  bool get known => relation == Relation.mine || relation == Relation.friend;

  /// Worth keeping when the history is cleared or trimmed.
  bool get kept => relation != Relation.unknown || label != null;

  String get title {
    if (label != null) return label!;
    if (name != null) return name!;
    if (kind == Kind.tracker) return maker == null ? 'Tracker' : '$maker tracker';
    if (kind == Kind.accessPoint) return 'Hidden Wi-Fi network';
    if (maker != null) {
      return '$maker ${kind == Kind.other || kind == Kind.phone ? 'device' : kind.label.toLowerCase()}';
    }
    return kind.label;
  }

  Map<String, Object?> toJson() => {
    'key': key,
    'id': radioId,
    'radio': radio.name,
    'first': first,
    'last': last,
    'kind': kind.name,
    'maker': maker,
    'name': name,
    'label': label,
    'sig': signature,
    'chg': changesAddress,
    'away': awayFromOwner,
    'since': addressSince,
    'n': addressChanges,
    'rssi': rssi,
    'freq': channelFreq,
    'sec': security,
    'rel': relation.name,
    'quiet': quietUntil,
    'alert': alertedAt,
    's': [for (final s in sightings) s.toJson()],
  };

  static Device fromJson(Map<String, dynamic> j) {
    final d =
        Device(
            key: j['key'] as String,
            radioId: j['id'] as String,
            radio: Radio.values.byName(j['radio'] as String),
            first: j['first'] as int,
            addressSince: j['since'] as int,
          )
          ..last = j['last'] as int
          ..kind = Kind.values.byName(j['kind'] as String)
          ..maker = j['maker'] as String?
          ..name = j['name'] as String?
          ..label = j['label'] as String?
          ..signature = j['sig'] as String
          ..changesAddress = j['chg'] as bool
          ..awayFromOwner = j['away'] as bool
          ..addressChanges = j['n'] as int
          ..rssi = j['rssi'] as int
          ..channelFreq = j['freq'] as int?
          ..security = j['sec'] as String?
          ..relation = Relation.values.byName(j['rel'] as String)
          ..quietUntil = j['quiet'] as int
          ..alertedAt = j['alert'] as int;
    d.sightings.addAll([for (final s in j['s'] as List) Sighting.fromJson(s as List)]);
    return d;
  }
}

class Contact {
  const Contact(this.name, this.number);
  final String name;
  final String number;

  Map<String, String> toJson() => {'name': name, 'number': number};
  static Contact fromJson(Map<String, dynamic> j) => Contact(j['name'] as String, j['number'] as String);
}

double metresBetween(double lat1, double lon1, double lat2, double lon2) {
  const r = 6371000.0;
  double rad(double d) => d * math.pi / 180;
  final a =
      math.pow(math.sin(rad(lat2 - lat1) / 2), 2) +
      math.cos(rad(lat1)) * math.cos(rad(lat2)) * math.pow(math.sin(rad(lon2 - lon1) / 2), 2);
  return 2 * r * math.asin(math.min(1, math.sqrt(a)));
}
