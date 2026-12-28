import 'models.dart';
import 'report.dart';

/// Police or general emergency number by country. 112 works from mobile
/// phones in most of the rest.
const _numbers = {
  'US': '911',
  'CA': '911',
  'MX': '911',
  'AR': '911',
  'PH': '911',
  'SA': '911',
  'GB': '999',
  'IE': '999',
  'SG': '999',
  'HK': '999',
  'MY': '999',
  'AE': '999',
  'BD': '999',
  'KE': '999',
  'AU': '000',
  'NZ': '111',
  'JP': '110',
  'CN': '110',
  'TW': '110',
  'BR': '190',
  'PK': '15',
  'LK': '119',
  'NP': '100',
  'TH': '191',
  'VN': '113',
  'ZA': '10111',
  'EG': '122',
  'IL': '100',
  'CL': '133',
  'CO': '123',
  'PE': '105',
};

String emergencyNumberFor(String country) => _numbers[country] ?? '112';

String helpMessage(Fix? fix, int now) {
  const call = 'Someone is following me. Call me now.';
  if (fix == null) return call;
  final old = (now - fix.t).abs() > 10 * 60 * 1000;
  final rough = fix.acc > 100 ? ', within about ${(fix.acc / 100).ceil() * 100} m' : '';
  final where = '${fix.lat.toStringAsFixed(5)},${fix.lon.toStringAsFixed(5)}';
  return '$call My ${old ? 'last known position, from' : 'position at'} ${when(fix.t, now)}$rough: '
      'https://maps.google.com/?q=$where';
}
