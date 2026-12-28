import 'dart:math' as math;

import 'classify.dart';
import 'models.dart';

/// Why a device was put at a level, in numbers the screens can show.
class Finding {
  const Finding(this.device, this.level, this.minutes, this.places, this.metres);
  final Device device;
  final Level level;
  final int minutes;
  final int places;
  final int metres;
}

/// Decides which devices are travelling with the user.
///
/// Time comes in with the events, so the whole thing can be replayed in a test.
class Engine {
  static const minute = 60 * 1000;
  static const placeRadius = 250.0;
  static const weakest = -92;
  static const maxDevices = 1500;
  static const maxSightings = 240;
  static const maxPath = 4000;

  /// Silence longer than this ends a stretch of travelling together.
  static const gap = 10 * minute;

  Sensitivity sensitivity = Sensitivity.balanced;
  int retentionDays = 7;

  final Map<String, Device> devices = {};
  final Map<String, Device> _byRadio = {};
  final List<Place> places = [];
  final Map<int, Place> _placeById = {};
  final List<Fix> path = [];

  /// Minutes in which scanning was running, with the place at that time.
  final List<Sighting> watched = [];

  final List<Device> _arrivals = [];

  int _place = 0;
  int _nextPlace = 1;
  int _nextKey = 1;
  int _lastFix = 0;
  int _lastEvent = 0;
  int _strangeScans = 0;

  int get currentPlaceId => _place;
  Place? place(int id) => _placeById[id];

  Place _addPlace(Place p) {
    places.add(p);
    return _placeById[p.id] = p;
  }

  /// The live record for a device a screen may have been holding for a while.
  Device? find(Device d) {
    final end = _end(d);
    return identical(devices[end.key], end) ? end : _byRadio[end.radioId];
  }

  /// The same, but puts the record back if it has been dropped since. What the
  /// user decides about a device must not be lost.
  Device keep(Device d) {
    final live = find(d);
    if (live != null) return live;
    final end = _end(d);
    devices[end.key] = end;
    return _byRadio[end.radioId] = end;
  }

  static Device _end(Device d) {
    var end = d;
    while (end.joinedTo != null) {
      end = end.joinedTo!;
    }
    return end;
  }

  // Input

  void onFix(Fix fix) {
    _followClock(fix.t);
    // A coarse position would jump between places that do not exist.
    if (fix.acc > 100) return;
    _lastFix = fix.t;
    final prev = path.isEmpty ? null : path.last;
    if (prev == null || fix.t - prev.t >= minute && metresBetween(prev.lat, prev.lon, fix.lat, fix.lon) > 30) {
      path.add(fix);
      if (path.length > maxPath) path.removeRange(0, path.length - maxPath);
    }

    final here = place(_place);
    if (here != null && here.located) {
      // A margin stops the edge between two places from flickering.
      if (metresBetween(here.lat!, here.lon!, fix.lat, fix.lon) <= placeRadius * 1.2) {
        here.last = fix.t;
        return;
      }
    }
    Place? nearest;
    var best = placeRadius;
    for (final p in places) {
      if (!p.located) continue;
      final d = metresBetween(p.lat!, p.lon!, fix.lat, fix.lon);
      if (d <= best) {
        nearest = p;
        best = d;
      }
    }
    // A place known only by its networks, and still current, is where this fix
    // was taken. Two records for one spot would look like a journey.
    final sinceHere = here == null ? -1 : fix.t - here.last;
    if (here != null && !here.located && _strangeScans == 0 && sinceHere >= 0 && sinceHere <= 2 * minute) {
      if (nearest == null) {
        here
          ..lat = fix.lat
          ..lon = fix.lon
          ..last = fix.t;
        return;
      }
      _merge(here, nearest);
    }
    nearest ??= _addPlace(Place(_nextPlace++, lat: fix.lat, lon: fix.lon, last: fix.t));
    nearest.last = fix.t;
    _place = nearest.id;
    _strangeScans = 0;
  }

  void _merge(Place twin, Place into) {
    for (final d in devices.values) {
      for (final s in d.sightings) {
        if (s.place == twin.id) s.place = into.id;
      }
    }
    for (final s in watched) {
      if (s.place == twin.id) s.place = into.id;
    }
    _remember(into, twin.networks);
    if (twin.safe) {
      into
        ..safe = true
        ..name ??= twin.name;
    }
    places.remove(twin);
    _placeById.remove(twin.id);
  }

  /// When the phone's clock is set back, this run is moved with it. Otherwise
  /// the time spent together would come out negative and hide a follower.
  void _followClock(int t) {
    final back = _lastEvent - t;
    _lastEvent = t;
    if (back <= 2 * minute) return;
    final by = (back / minute).round() * minute;
    var from = watched.isEmpty ? t : watched.last.t;
    for (var i = watched.length - 1; i > 0 && watched[i].t - watched[i - 1].t <= gap; i--) {
      from = watched[i - 1].t;
    }
    int moved(int v) => v >= from ? v - by : v;
    void move(List<Sighting> list) {
      if (list.isEmpty || list.last.t < from) return;
      final all = [for (final s in list) Sighting(moved(s.t), s.rssi, s.place)]..sort((a, b) => a.t.compareTo(b.t));
      list.clear();
      for (final s in all) {
        if (list.isEmpty || list.last.t != s.t) list.add(s);
      }
    }

    move(watched);
    for (final d in devices.values) {
      move(d.sightings);
      d
        ..first = moved(d.first)
        ..last = moved(d.last)
        ..addressSince = moved(d.addressSince)
        ..alertedAt = moved(d.alertedAt)
        ..quietUntil = moved(d.quietUntil);
    }
    for (final p in places) {
      p.last = moved(p.last);
    }
    final fixes = [for (final f in path) Fix(moved(f.t), f.lat, f.lon, f.acc)]..sort((a, b) => a.t.compareTo(b.t));
    path
      ..clear()
      ..addAll(fixes);
    _lastFix = moved(_lastFix);
  }

  void onWifi(int t, List<Map<String, Object?>> items) {
    _followClock(t);
    _notePresence(t);
    _placeFromNetworks(t, {
      for (final i in items)
        if (classifyWifi(i['ssid'] as String? ?? '') == Kind.accessPoint) i['bssid'] as String,
    });
    for (final i in items) {
      final rssi = i['rssi'] as int;
      if (rssi < weakest) continue;
      final bssid = i['bssid'] as String;
      final ssid = (i['ssid'] as String? ?? '').trim();
      final d = _byRadio[bssid] ?? _add(bssid, Radio.wifi, t);
      d
        ..kind = classifyWifi(ssid)
        ..name = ssid.isEmpty ? null : _clean(ssid)
        ..channelFreq = i['freq'] as int?
        ..security = i['security'] as String?;
      _see(d, t, rssi);
    }
    _trim(t);
  }

  void onBluetooth(int t, List<Map<String, Object?>> items) {
    _followClock(t);
    _notePresence(t);
    for (final i in items) {
      final rssi = i['rssi'] as int;
      if (rssi < weakest) continue;
      final id = i['id'] as String;
      final raw = (i['name'] as String?)?.trim();
      final name = raw == null || raw.isEmpty ? null : _clean(raw);
      final traits = classifyBluetooth(
        name: name,
        company: i['company'] as int?,
        mfr: i['mfr'] as String?,
        services: (i['services'] as List?)?.cast<String>() ?? const [],
        serviceData: (i['serviceData'] as Map?)?.cast<String, String>() ?? const {},
        tx: i['tx'] as int?,
      );
      var d = _byRadio[id];
      final isNew = d == null;
      d ??= _add(id, Radio.bluetooth, t);
      d.changesAddress = addressIsTemporary(id, i['addrType'] as String? ?? 'unknown');
      // Devices alternate between a full and a short advertisement; keep the
      // more telling one.
      if (isNew || traits.kind != Kind.other || d.kind == Kind.other) {
        d
          ..kind = traits.kind
          ..maker = traits.maker ?? d.maker;
      }
      if (isNew || name != null) d.name = name;
      if (isNew) d.signature = traits.signature;
      d.awayFromOwner = traits.awayFromOwner;
      if (isNew && d.changesAddress) _arrivals.add(d);
      _see(d, t, rssi);
    }
    _joinAddresses(t);
    _trim(t);
  }

  static String _clean(String s) {
    final printable = s.replaceAll(RegExp(r'[\x00-\x1f\x7f-\x9f\u200b-\u200f\u202a-\u202e\u2066-\u2069]'), '');
    return printable.length > 40 ? printable.substring(0, 40) : printable;
  }

  Device _add(String id, Radio radio, int t) {
    final d = Device(key: '${radio.name[0]}${_nextKey++}', radioId: id, radio: radio, first: t, addressSince: t);
    devices[d.key] = d;
    _byRadio[id] = d;
    return d;
  }

  void _see(Device d, int t, int rssi) {
    d
      ..last = t
      ..rssi = rssi;
    final m = t - t % minute;
    if (d.sightings.isNotEmpty && d.sightings.last.t == m) {
      final s = d.sightings.last;
      s.rssi = math.max(s.rssi, rssi);
      s.place = _place;
      return;
    }
    d.sightings.add(Sighting(m, rssi, _place));
    if (d.sightings.length > maxSightings) d.sightings.removeAt(0);
  }

  void _notePresence(int t) {
    final m = t - t % minute;
    if (watched.isEmpty || watched.last.t != m) {
      watched.add(Sighting(m, 0, _place));
      if (watched.length > 7 * 24 * 60) watched.removeAt(0);
    } else {
      watched.last.place = _place;
    }
  }

  /// Phones replace their address every quarter of an hour or so. A new one is
  /// joined to an old one when the old went quiet as the new appeared, both look
  /// the same and sound as close, and there is only one way to pair them.
  void _joinAddresses(int t) {
    _arrivals.removeWhere((d) => t - d.first > 45000 || !identical(devices[d.key], d));
    for (final fresh in _arrivals.toList()) {
      if (t - fresh.first < 6000 || fresh.kept) continue;
      bool sameMoment(Device o) => o.signature == fresh.signature && (o.first - fresh.first).abs() <= 20000;
      if (_arrivals.where(sameMoment).length != 1) continue;
      final fits = [
        for (final d in devices.values)
          if (!identical(d, fresh) &&
              d.radio == Radio.bluetooth &&
              d.changesAddress &&
              d.signature == fresh.signature &&
              t - d.last >= 6000 &&
              d.last - fresh.first <= 3000 &&
              fresh.first - d.last <= 20000 &&
              fresh.first - d.addressSince >= 5 * minute &&
              (d.rssi - fresh.rssi).abs() <= 12)
            d,
      ];
      if (fits.length != 1) continue;
      _join(fits.single, fresh);
      _arrivals.remove(fresh);
    }
  }

  void _join(Device old, Device fresh) {
    fresh.joinedTo = old;
    devices.remove(fresh.key);
    _byRadio.remove(old.radioId);
    old
      ..radioId = fresh.radioId
      ..addressSince = fresh.first
      ..addressChanges += 1
      ..awayFromOwner = fresh.awayFromOwner
      ..last = fresh.last
      ..rssi = fresh.rssi;
    _byRadio[old.radioId] = old;
    for (final s in fresh.sightings) {
      if (old.sightings.isEmpty || old.sightings.last.t < s.t) old.sightings.add(s);
    }
  }

  /// Stand-in for position: a mostly different set of networks, twice in a
  /// row, is a different place.
  void _placeFromNetworks(int t, Set<String> now) {
    if (now.length < 3) return;
    final here = place(_place);
    final hasPosition = t - _lastFix < 3 * minute;
    if (hasPosition) {
      if (here != null) _remember(here, now);
      return;
    }
    double overlap(Place p) =>
        p.networks.isEmpty ? 0 : now.where(p.networks.contains).length / math.min(now.length, p.networks.length);
    if (here != null && overlap(here) >= 0.2) {
      _strangeScans = 0;
      here.last = t;
      _remember(here, now);
      return;
    }
    if (here != null && ++_strangeScans < 2) return;
    _strangeScans = 0;
    Place? match;
    for (final p in places) {
      if (overlap(p) >= 0.3) {
        match = p;
        break;
      }
    }
    match ??= _addPlace(Place(_nextPlace++, last: t));
    _remember(match, now);
    match.last = t;
    _place = match.id;
  }

  static void _remember(Place p, Set<String> networks) {
    for (final n in networks) {
      if (p.networks.length >= 40) return;
      p.networks.add(n);
    }
  }

  // Judgement

  Finding judge(Device d, int now) {
    final counted = <Sighting>[];
    for (final s in d.sightings) {
      if (now - s.t > 24 * 60 * minute) continue;
      if (s.place == 0 || (place(s.place)?.safe ?? false)) continue;
      counted.add(s);
    }
    var start = counted.length;
    for (var i = counted.length - 1; i >= 0; i--) {
      if (i < counted.length - 1 && counted[i + 1].t - counted[i].t > gap) break;
      start = i;
    }
    final stretch = counted.sublist(start);
    final minutes = stretch.isEmpty ? 0 : (stretch.last.t - stretch.first.t) ~/ minute;
    final stretchPlaces = {for (final s in stretch) s.place};
    final spread = _spread(stretchPlaces);

    Finding at(Level level, [Set<int>? where, double? far]) =>
        Finding(d, level, minutes, (where ?? stretchPlaces).length, (far ?? spread ?? 0).round());

    final near = now - d.last <= gap;
    if (d.relation == Relation.blocked) {
      return at(now - d.last <= 2 * minute ? Level.blocked : Level.clear);
    }
    if (d.known || !near) return at(Level.clear);

    // A tag that has left its owner should not be moving with somebody else,
    // so it takes less to report one.
    final tag = d.kind == Kind.tracker && d.awayFromOwner;
    final needMinutes = tag ? math.min(10, sensitivity.minutes) : sensitivity.minutes;
    final needPlaces = tag ? 2 : sensitivity.places;
    final needSpread = tag ? 400 : sensitivity.spread;
    bool farEnough(double? metres) => metres == null || metres >= needSpread;

    if (stretch.length >= 5 && minutes >= needMinutes && stretchPlaces.length >= needPlaces && farEnough(spread)) {
      return at(Level.following);
    }

    // The same device on separate occasions in separate places.
    final allPlaces = {for (final s in counted) s.place};
    var visits = counted.isEmpty ? 0 : 1;
    for (var i = 1; i < counted.length; i++) {
      if (counted[i].t - counted[i - 1].t > gap && counted[i].place != counted[i - 1].place) visits++;
    }
    final allSpread = _spread(allPlaces);
    if (visits >= 3 && allPlaces.length > needPlaces && farEnough(allSpread)) {
      return at(Level.following, allPlaces, allSpread);
    }

    if (minutes * 2 >= needMinutes && stretchPlaces.length >= 2 && stretch.length >= 3) {
      return at(Level.watch);
    }
    return at(Level.clear);
  }

  double? _spread(Set<int> ids) {
    final located = [for (final id in ids) place(id)].whereType<Place>().where((p) => p.located).toList();
    if (located.length < 2 && located.length < ids.length) return null;
    var most = 0.0;
    for (var i = 0; i < located.length; i++) {
      for (var j = i + 1; j < located.length; j++) {
        most = math.max(most, metresBetween(located[i].lat!, located[i].lon!, located[j].lat!, located[j].lon!));
      }
    }
    return most;
  }

  // Upkeep

  void _trim(int t) {
    if (devices.length <= maxDevices) return;
    // First those not heard for a day, which no longer count. Then those heard
    // for the fewest minutes, so a flood of made-up addresses cannot push out
    // something that has really been around. Evidence of a tail goes last.
    int rank(Device d) => d.alertedAt > 0 ? 2 : (t - d.last > 24 * 60 * minute ? 0 : 1);
    final spare = devices.values.where((d) => !d.kept).toList()
      ..sort((a, b) {
        final byRank = rank(a).compareTo(rank(b));
        if (byRank != 0) return byRank;
        final byMinutes = a.sightings.length.compareTo(b.sightings.length);
        return byMinutes != 0 ? byMinutes : a.last.compareTo(b.last);
      });
    for (final d in spare.take(devices.length - maxDevices + 150)) {
      forget(d);
    }
  }

  void forget(Device d) {
    devices.remove(d.key);
    if (identical(_byRadio[d.radioId], d)) _byRadio.remove(d.radioId);
  }

  /// Applies the retention period. Devices heard only briefly go after a day.
  void expire(int now) {
    final oldest = now - retentionDays * 24 * 60 * minute;
    for (final d in devices.values.toList()) {
      d.sightings.removeWhere((s) => s.t < oldest);
      if (d.kept) continue;
      final brief = d.sightings.length < 3 && now - d.last > 24 * 60 * minute;
      if (d.last < oldest || brief) forget(d);
    }
    path.removeWhere((f) => f.t < oldest);
    watched.removeWhere((s) => s.t < oldest);
    final used = {
      for (final d in devices.values)
        for (final s in d.sightings) s.place,
    };
    places.removeWhere((p) => !p.safe && p.id != _place && p.last < oldest && !used.contains(p.id));
    _placeById
      ..clear()
      ..addEntries([for (final p in places) MapEntry(p.id, p)]);
  }

  Map<String, Object?> toJson() => {
    'devices': [for (final d in devices.values) d.toJson()],
    'places': [for (final p in places) p.toJson()],
    'path': [for (final f in path) f.toJson()],
    'watched': [for (final s in watched) s.toJson()],
    'place': _place,
    'nextPlace': _nextPlace,
    'nextKey': _nextKey,
  };

  void restore(Map<String, dynamic> j) {
    clear();
    for (final e in j['devices'] as List) {
      final d = Device.fromJson(e as Map<String, dynamic>);
      devices[d.key] = d;
      _byRadio[d.radioId] = d;
    }
    for (final p in j['places'] as List) {
      _addPlace(Place.fromJson(p as Map<String, dynamic>));
    }
    path.addAll([for (final f in j['path'] as List) Fix.fromJson(f as List)]);
    watched.addAll([for (final s in j['watched'] as List) Sighting.fromJson(s as List)]);
    _place = j['place'] as int;
    _nextPlace = j['nextPlace'] as int;
    _nextKey = j['nextKey'] as int;
  }

  void clear() {
    devices.clear();
    _byRadio.clear();
    places.clear();
    _placeById.clear();
    path.clear();
    watched.clear();
    _arrivals.clear();
    _place = 0;
    _nextPlace = 1;
    _strangeScans = 0;
    _lastFix = 0;
    _lastEvent = 0;
  }
}
