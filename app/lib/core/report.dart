import 'engine.dart';
import 'models.dart';

String two(int n) => n.toString().padLeft(2, '0');

String clock(int t) {
  final d = DateTime.fromMillisecondsSinceEpoch(t);
  return '${two(d.hour)}:${two(d.minute)}';
}

const _months = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

String day(int t) {
  final d = DateTime.fromMillisecondsSinceEpoch(t);
  return '${d.day} ${_months[d.month - 1]} ${d.year}';
}

/// "14:05" today, "26 Dec, 14:05" before that.
String when(int t, int now) {
  if (day(t) == day(now)) return clock(t);
  final d = DateTime.fromMillisecondsSinceEpoch(t);
  return '${d.day} ${_months[d.month - 1]}, ${clock(t)}';
}

String count(int n, String one, [String? many]) => '$n ${n == 1 ? one : many ?? '${one}s'}';

String span(int minutes) {
  if (minutes < 1) return 'under a minute';
  if (minutes < 60) return count(minutes, 'minute');
  final h = minutes ~/ 60, m = minutes % 60;
  return m == 0 ? count(h, 'hour') : '$h h $m min';
}

String distance(int metres) =>
    metres < 1000 ? '${metres ~/ 10 * 10}\u00a0m' : '${(metres / 1000).toStringAsFixed(1)}\u00a0km';

String evidence(Finding f) =>
    [span(f.minutes), count(f.places, 'place'), if (f.metres >= 100) '${distance(f.metres)} apart'].join(', ');

/// Plain text, so it can be sent to anyone and read anywhere.
String buildReport(Engine e, Device d, int now) {
  // As of the last sighting, so a report sent days later still says it.
  final f = e.judge(d, d.last);
  final out = StringBuffer()
    ..writeln('Backsight sighting report')
    ..writeln('Written ${day(now)}, ${clock(now)}')
    ..writeln()
    ..writeln('Device: ${d.title}')
    ..writeln('Type: ${d.kind.label}')
    ..writeln('Radio: ${d.radio == Radio.wifi ? 'Wi-Fi' : 'Bluetooth'}')
    ..writeln('Address: ${d.radioId}');
  if (d.addressChanges > 0) {
    out.writeln(
      'Address changed ${count(d.addressChanges, 'time')}. '
      'The entries were joined by matching signals, so this could be more than one device.',
    );
  }
  out
    ..writeln('First heard: ${day(d.first)}, ${clock(d.first)}')
    ..writeln('Last heard: ${day(d.last)}, ${clock(d.last)}')
    ..writeln('Latest stretch together: ${evidence(f)}')
    ..writeln()
    ..writeln('Sightings (time, signal in dBm, area)');
  var lastDay = '';
  for (final s in d.sightings) {
    final thisDay = day(s.t);
    if (thisDay != lastDay) out.writeln(thisDay);
    lastDay = thisDay;
    final p = e.place(s.place);
    final where = p != null && p.located
        ? '${p.lat!.toStringAsFixed(5)}, ${p.lon!.toStringAsFixed(5)}'
        : 'position unknown';
    out.writeln('  ${clock(s.t)}  ${s.rssi}  $where');
  }
  out
    ..writeln()
    ..writeln(
      'Areas are accurate to about ${Engine.placeRadius.round()} m. '
      'This records radio signals. It does not show who carried the device or why.',
    );
  return out.toString();
}
