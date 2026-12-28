import 'dart:async';
import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import 'core/emergency.dart';
import 'core/engine.dart';
import 'core/models.dart';
import 'core/native.dart';
import 'core/report.dart';

enum Phase { loading, damaged, welcome, locked, ready }

class Settings {
  bool accepted = false;
  bool appLock = false;
  bool hideScreen = false;
  String? emergencyNumber;
  List<Contact> contacts = [];

  Map<String, Object?> toJson() => {
    'accepted': accepted,
    'lock': appLock,
    'hide': hideScreen,
    'number': emergencyNumber,
    'contacts': [for (final c in contacts) c.toJson()],
  };

  static Settings fromJson(Map<String, dynamic> j) => Settings()
    ..accepted = j['accepted'] as bool
    ..appLock = j['lock'] as bool
    ..hideScreen = j['hide'] as bool
    ..emergencyNumber = j['number'] as String?
    ..contacts = [for (final c in j['contacts'] as List) Contact.fromJson(c as Map<String, dynamic>)];
}

class AppState extends ChangeNotifier with WidgetsBindingObserver {
  AppState({this.native = const Native(), int Function()? clock})
    : _clock = clock ?? (() => DateTime.now().millisecondsSinceEpoch);

  final Native native;
  final int Function() _clock;
  final Engine engine = Engine();
  Settings settings = Settings();

  Phase phase = Phase.loading;
  DeviceInfo info = const DeviceInfo('', '', '', false);
  Permissions permissions = const Permissions(Access.denied, Access.denied, Access.denied);
  bool running = false;
  bool bluetoothOn = true;
  bool wifiOn = true;
  bool locationOn = true;
  bool siren = false;
  String? problem;

  /// Why the last call, text or report did not go out.
  String? outbound;

  /// Why the app will not unlock, if it is not the user's finger.
  String? lockProblem;
  String? eraseProblem;
  bool locating = false;
  int startedAt = 0;
  Fix? lastFix;

  /// Devices worth showing on the first screen, most serious first.
  List<Finding> findings = const [];

  /// Set when an alert was tapped. The shell shows the device and clears it.
  String? toOpen;

  StreamSubscription<Map<Object?, Object?>>? _events;
  Timer? _timer;
  bool _dirty = false;
  Future<void>? _saving;
  bool _erasing = false;
  bool _urgent = false;
  Timer? _lockTimer;
  final Stopwatch _hidden = Stopwatch();
  int _lastJudged = 0;
  int _lastSaved = 0;
  int _lastExpired = 0;
  int _hiddenAt = 0;
  String _status = '';

  int get now => _clock();
  String get emergencyNumber => settings.emergencyNumber ?? emergencyNumberFor(info.country);
  bool get isIos => info.platform == 'ios';

  Future<void> load() async {
    WidgetsBinding.instance
      ..removeObserver(this)
      ..addObserver(this);
    info = await native.info();
    try {
      final bytes = await native.loadVault();
      if (bytes != null) {
        final j = jsonDecode(utf8.decode(bytes)) as Map<String, dynamic>;
        settings = Settings.fromJson(j['settings'] as Map<String, dynamic>);
        engine
          ..sensitivity = Sensitivity.values.byName(j['sensitivity'] as String)
          ..retentionDays = j['days'] as int
          ..restore(j['engine'] as Map<String, dynamic>);
        startedAt = j['started'] as int;
      }
    } catch (_) {
      // Never carry on with empty data: the next save would overwrite evidence.
      phase = Phase.damaged;
      notifyListeners();
      await _stopBlind();
      return;
    }
    await _begin();
  }

  /// Without its records nothing is judged, so scanning on would be a lie.
  Future<void> _stopBlind() async {
    try {
      if (!await native.isRunning()) return;
      await native.stop();
      running = false;
      await native.alert('vault', 'Protection stopped', 'Open Backsight. Your records won’t open.');
    } on PlatformException {
      // The screen already says that something is wrong.
    }
  }

  Future<void> _begin() async {
    permissions = await native.permissions();
    running = await native.isRunning();
    toOpen = await native.takeOpened();
    await native.secureScreen(settings.hideScreen);
    _events ??= native.events().listen(_onEvent);
    _timer ??= Timer.periodic(const Duration(seconds: 15), (_) => _tick());
    phase = !settings.accepted
        ? Phase.welcome
        : settings.appLock
        ? Phase.locked
        : Phase.ready;
    _tick();
    notifyListeners();
  }

  void _onEvent(Map<Object?, Object?> e) {
    switch (e['type']) {
      case 'ble':
        engine.onBluetooth(e['t'] as int, _items(e));
        _heard();
      case 'wifi':
        engine.onWifi(e['t'] as int, _items(e));
        _heard();
      case 'fix':
        final fix = Fix(
          e['t'] as int,
          (e['lat'] as num).toDouble(),
          (e['lon'] as num).toDouble(),
          (e['acc'] as num).toDouble(),
        );
        engine.onFix(fix);
        // A rough fix must not replace a good one that is still fresh.
        final last = lastFix;
        final worse = last != null && fix.acc > 100 && fix.acc > last.acc && (fix.t - last.t).abs() < _fresh;
        if (!worse) lastFix = fix;
        _dirty = true;
      case 'state':
        running = e['running'] as bool;
        bluetoothOn = e['bluetooth'] as bool;
        wifiOn = e['wifi'] as bool;
        final hadLocation = locationOn;
        locationOn = e['location'] as bool;
        if (running && hadLocation && !locationOn) {
          native.alert('radios', 'Location is off', 'Backsight can’t scan until you turn it on.');
        } else if (!hadLocation && (locationOn || !running)) {
          native.cancelAlert('radios');
        }
        _judge();
        notifyListeners();
      case 'open':
        toOpen = e['id'] as String?;
        notifyListeners();
      case 'stopped':
        running = false;
        save();
        notifyListeners();
    }
  }

  static List<Map<String, Object?>> _items(Map<Object?, Object?> e) => [
    for (final i in e['items'] as List) (i as Map).cast<String, Object?>(),
  ];

  void _heard() {
    _dirty = true;
    _followClock();
    if (now - _lastJudged >= 4000) _judge();
    _saveAlerts();
    notifyListeners();
  }

  static const _fresh = 2 * Engine.minute;

  /// After the clock is set back these would otherwise wait for the old time.
  void _followClock() {
    final t = now;
    if (_lastJudged > t) _lastJudged = 0;
    if (_lastSaved > t) _lastSaved = 0;
    if (_lastExpired > t) _lastExpired = t;
  }

  /// An alert is evidence, so it does not wait for the next routine save.
  void _saveAlerts() {
    if (!_urgent) return;
    _urgent = false;
    save();
  }

  void _judge() {
    final t = _lastJudged = now;
    final found = <Finding>[];
    for (final d in engine.devices.values) {
      if (t - d.last > Engine.gap) continue;
      final f = engine.judge(d, t);
      if (f.level == Level.clear) continue;
      found.add(f);
      _maybeAlert(f, t);
    }
    found.sort((a, b) {
      final byLevel = b.level.index.compareTo(a.level.index);
      return byLevel != 0 ? byLevel : b.minutes.compareTo(a.minutes);
    });
    findings = found;
    if (running) {
      final worst = found.where((f) => f.level.index >= Level.following.index).length;
      final status = !locationOn
          ? 'Location is off. Not scanning.'
          : worst > 0
          ? '${count(worst, 'device')} moving with you'
          : !bluetoothOn
          ? 'Bluetooth is off. Phones and trackers are missed.'
          : 'No tail found';
      if (status != _status) {
        _status = status;
        native.setStatus('Backsight is on', status);
      }
    }
  }

  void _maybeAlert(Finding f, int t) {
    final d = f.device;
    if (f.level == Level.watch || t < d.quietUntil) return;
    final pause = f.level == Level.blocked ? 10 : 30;
    if (t - d.alertedAt < pause * Engine.minute) return;
    d.alertedAt = t;
    _dirty = true;
    _urgent = true;
    if (f.level == Level.blocked) {
      native.alert(d.key, '${d.title} is back', 'You blocked it. It’s near you now.');
    } else {
      native.alert(d.key, 'You’ve got a tail', '${d.title}: ${evidence(f)}.');
    }
  }

  void _tick() {
    if (phase == Phase.damaged) return;
    _followClock();
    final t = now;
    _judge();
    _saveAlerts();
    if (t - _lastExpired > 60 * Engine.minute) {
      _lastExpired = t;
      engine.expire(t);
      _dirty = true;
    }
    // Each save rewrites the whole file. A crash costs five minutes at most,
    // which is less than the gap that would break up a stretch.
    if (_dirty && t - _lastSaved > 5 * Engine.minute) save();
    notifyListeners();
  }

  // Saving. Never two writes at once.

  Future<void> save() async {
    if (phase == Phase.damaged || phase == Phase.loading || _erasing) return;
    await _written();
    if (_erasing) return;
    _dirty = false;
    _lastSaved = now;
    final write = native.saveVault(utf8.encode(jsonEncode(_snapshot())));
    _saving = write;
    try {
      await write;
    } on PlatformException {
      _dirty = true;
      problem = 'Couldn’t save. Free up storage.';
      notifyListeners();
    } finally {
      _saving = null;
    }
  }

  Future<void> _written() async {
    while (_saving != null) {
      try {
        await _saving;
      } on PlatformException {
        // Reported by the save that made it.
      }
    }
  }

  Map<String, Object?> _snapshot() => {
    'version': 1,
    'settings': settings.toJson(),
    'sensitivity': engine.sensitivity.name,
    'days': engine.retentionDays,
    'started': startedAt,
    'engine': engine.toJson(),
  };

  /// Everything held, as one readable file.
  Future<void> exportAll() => _handOver(
    () => native.exportFile(
      'backsight-${DateTime.fromMillisecondsSinceEpoch(now).toIso8601String().substring(0, 10)}.json',
      utf8.encode(const JsonEncoder.withIndent('  ').convert(_snapshot())),
    ),
    'The file couldn’t be saved.',
  );

  void _changed() {
    _judge();
    _urgent = false;
    notifyListeners();
    save();
  }

  // What the screens can do

  Future<void> accept() async {
    settings.accepted = true;
    phase = Phase.ready;
    _changed();
  }

  Future<void> refreshPermissions() async {
    permissions = await native.permissions();
    notifyListeners();
  }

  Future<void> askPermissions() async {
    permissions = await native.requestPermissions();
    notifyListeners();
  }

  Future<void> startWatching() async {
    problem = null;
    if (!permissions.canWatch || permissions.notifications != Access.granted) await askPermissions();
    if (!permissions.canWatch) {
      problem = 'Allow location and nearby devices. It can’t run without them.';
      notifyListeners();
      return;
    }
    problem = await native.start();
    if (problem == null) {
      running = true;
      _status = '';
      startedAt = now;
    }
    _changed();
  }

  Future<void> stopWatching() async {
    await native.stop();
    running = false;
    _changed();
  }

  void setRelation(Device d, Relation r) {
    _decide(
      d,
      (x) => x
        ..relation = r
        ..alertedAt = 0
        ..quietUntil = 0,
    );
    _changed();
  }

  /// A screen can hold a record that has been trimmed or joined meanwhile, so
  /// the choice goes to the live one as well.
  void _decide(Device d, void Function(Device) change) {
    final live = engine.keep(d);
    for (final x in {live, d}) {
      change(x);
      native.cancelAlert(x.key);
    }
  }

  void quiet(Device d) {
    final until = now + 60 * Engine.minute;
    _decide(d, (x) => x.quietUntil = until);
    _changed();
  }

  void rename(Device d, String label) {
    final name = label.trim().isEmpty ? null : label.trim();
    for (final x in {engine.keep(d), d}) {
      x.label = name;
    }
    _changed();
  }

  void forget(Device d) {
    final live = engine.find(d) ?? d;
    native.cancelAlert(live.key);
    engine.forget(live);
    _changed();
  }

  void setSafe(Place p, String? name) {
    p
      ..safe = name != null
      ..name = name;
    _changed();
  }

  void setSensitivity(Sensitivity s) {
    engine.sensitivity = s;
    _changed();
  }

  void setRetention(int days) {
    engine
      ..retentionDays = days
      ..expire(now);
    _changed();
  }

  void setContacts(List<Contact> contacts) {
    settings.contacts = contacts;
    _changed();
  }

  void setEmergencyNumber(String? number) {
    settings.emergencyNumber = number;
    _changed();
  }

  Future<bool> setAppLock(bool on) async {
    if (!await native.authenticate(on ? 'Turn on app lock' : 'Turn off app lock')) return false;
    settings.appLock = on;
    _changed();
    return true;
  }

  Future<void> setHideScreen(bool on) async {
    await native.secureScreen(on);
    settings.hideScreen = on;
    _changed();
  }

  Future<void> unlock() async {
    if (await native.authenticate('Unlock Backsight')) {
      lockProblem = null;
      phase = Phase.ready;
    } else {
      lockProblem = await native.canAuthenticate()
          ? null
          : 'This phone has no screen lock any more. Set one to open Backsight.';
    }
    notifyListeners();
  }

  Future<void> setSiren(bool on) async {
    await native.siren(on);
    siren = on;
    notifyListeners();
  }

  /// The best position there is, if it is less than a day old.
  Fix? get lastKnown {
    final last = lastFix, walked = engine.path.lastOrNull;
    final best = last == null || (walked != null && walked.t > last.t) ? walked : last;
    return best != null && (now - best.t).abs() < 24 * 60 * Engine.minute ? best : null;
  }

  bool get positionIsFresh => lastFix != null && (now - lastFix!.t).abs() <= _fresh;

  Future<void> textPosition() async {
    if (locating) return;
    if (!positionIsFresh) {
      locating = true;
      notifyListeners();
      try {
        final fix = await native.locate().timeout(const Duration(seconds: 9));
        final last = lastKnown;
        final rough = fix != null && fix.acc > 500 && last != null && now - last.t < 30 * Engine.minute;
        if (fix != null && !rough) lastFix = fix;
      } catch (_) {
        // The text matters more than the position. It goes out either way.
      }
      locating = false;
    }
    await _handOver(
      () => native.sms([for (final c in settings.contacts) c.number], helpMessage(lastKnown, now)),
      'This phone has no app for texts.',
    );
  }

  Future<void> call(String number) =>
      _handOver(() => native.dial(number), 'This phone can’t make calls. Use another one to call $number.');

  Future<void> sendReport(Device d) => _handOver(
    () => native.share('Backsight sighting report', buildReport(engine, d, now)),
    'No app on this phone can take the report.',
  );

  /// Hands something to another app and says so if there is none. An SOS button
  /// that does nothing would be worse than none.
  Future<void> _handOver(Future<void> Function() action, String failed) async {
    outbound = null;
    try {
      await action();
    } on PlatformException {
      outbound = failed;
    }
    notifyListeners();
  }

  Future<void> eraseAll() async {
    if (_erasing) return;
    // From here nothing may be saved, or the old records would come back.
    _erasing = true;
    eraseProblem = null;
    try {
      await native.stop();
      running = false;
      await _written();
      for (final d in engine.devices.values) {
        native.cancelAlert(d.key);
      }
      await native.wipeVault();
      engine
        ..clear()
        ..sensitivity = Sensitivity.balanced
        ..retentionDays = 7;
      settings = Settings();
      findings = const [];
      lastFix = null;
      problem = null;
      outbound = null;
      startedAt = 0;
      _dirty = false;
      _urgent = false;
    } on PlatformException {
      eraseProblem = 'Couldn’t erase everything. Try again.';
      notifyListeners();
      return;
    } finally {
      _erasing = false;
    }
    await _begin();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.paused) {
      if (phase == Phase.ready) {
        _hiddenAt = now;
        _hidden
          ..reset()
          ..start();
        _lockTimer?.cancel();
        _lockTimer = Timer(const Duration(seconds: 30), _lock);
      }
      if (phase == Phase.ready || phase == Phase.locked) save();
    } else if (state == AppLifecycleState.resumed) {
      _lockTimer?.cancel();
      if (_hiddenAt > 0) {
        // The wall clock alone could be set back to slip past the lock.
        final away = now - _hiddenAt;
        if (away < 0 || away > 30000 || _hidden.elapsedMilliseconds > 30000) _lock();
      }
      _hiddenAt = 0;
      _hidden.stop();
      lockProblem = null;
      if (phase != Phase.loading && phase != Phase.damaged) refreshPermissions();
      notifyListeners();
    }
  }

  void _lock() {
    if (phase != Phase.ready || !settings.appLock) return;
    phase = Phase.locked;
    notifyListeners();
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _events?.cancel();
    _timer?.cancel();
    _lockTimer?.cancel();
    super.dispose();
  }
}

class Scope extends InheritedNotifier<AppState> {
  const Scope({super.key, required AppState state, required super.child}) : super(notifier: state);

  static AppState of(BuildContext context) => context.dependOnInheritedWidgetOfExactType<Scope>()!.notifier!;
}
