import 'package:dekki/features/join/invite_code.dart';
import 'package:flutter_test/flutter_test.dart';

/// Normalization must match `InviteCode::parse` in `crates/invite` exactly,
/// including refusing `U` and non-ASCII input, so a code the app accepts
/// is one the service accepts.
void main() {
  test('normalizes Crockford aliases, case and separators', () {
    expect(normalizeInviteCode(' oliz- 2abY '), '011Z-2ABY');
    expect(normalizeInviteCode('k7qx4mnd'), 'K7QX-4MND');
    expect(normalizeInviteCode('K7QX 4MND'), 'K7QX-4MND');
    expect(normalizeInviteCode('k7qx-4mnd'), 'K7QX-4MND');
    expect(normalizeInviteCode('K7QX\t4MND\n'), 'K7QX-4MND');
  });

  test('refuses wrong lengths, U, unknown characters and non-ASCII', () {
    for (final invalid in [
      '0123',
      '0123-45678',
      '0123-456U',
      '0123-456\uFF21',
      'K7QX-4MN!',
      'K7QX-4MN',
      '',
      // Vertical tab is not ASCII whitespace to Rust's
      // `u8::is_ascii_whitespace`, so it is refused, not stripped.
      'K7QX\x0B4MND',
    ]) {
      expect(normalizeInviteCode(invalid), isNull, reason: invalid);
    }
  });

  test('formats and links a canonical code', () {
    expect(formatInviteCode('K7QX4MND'), 'K7QX-4MND');
    expect(spelledInviteCode('K7QX-4MND'), 'K 7 Q X, 4 M N D');
    expect(
      joinLinkForCode('K7QX-4MND').toString(),
      'https://play.dekki.games/j/K7QX-4MND',
    );
    expect(
      joinLinkForCode(
        'K7QX-4MND',
        base: Uri.parse('https://example.test'),
      ).toString(),
      'https://example.test/j/K7QX-4MND',
    );
  });
}
