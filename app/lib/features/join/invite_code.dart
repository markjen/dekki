/// Invite-code normalization, formatting and join links (#81).
///
/// The code format is the eight-character Crockford Base32 code from
/// `crates/invite` (`ABCD-EFGH` for sharing): case-insensitive, separators
/// ignored on entry, `O` reads as `0` and `I`/`L` read as `1`. This file
/// mirrors `InviteCode::parse` exactly, including refusing `U` and
/// non-ASCII input, so a code the app accepts is one the service accepts.
///
/// Invite codes are secrets for their table: never pass a code to a logger,
/// analytics event or crash report. Only the share sheet (an explicit user
/// action) and the join/create RPCs may carry one.
library;

/// The canonical display form of a normalized 8-character code.
String formatInviteCode(String normalized) =>
    '${normalized.substring(0, 4)}-${normalized.substring(4)}';

/// [canonicalCode] spelled for a screen reader, group by group:
/// `K7QX-4MND` reads as "K 7 Q X, 4 M N D". The bare token is read
/// as a word (or with the grouping dropped), so a listener cannot
/// transcribe it (#115). Codes are ASCII Crockford, so splitting on
/// code units is exact.
String spelledInviteCode(String canonicalCode) => canonicalCode
    .split('-')
    .map((group) => group.split('').join(' '))
    .join(', ');

/// Normalizes pasted or typed input to its canonical `XXXX-XXXX` form.
///
/// Returns `null` when the input is not an 8-character Crockford code
/// after stripping hyphens and ASCII whitespace and applying the
/// Crockford aliases (`O` -> `0`, `I`/`L` -> `1`). Vertical tab (0x0B)
/// is not a separator here: Rust's `u8::is_ascii_whitespace` excludes
/// it, so a code containing one is refused, matching `InviteCode::parse`.
String? normalizeInviteCode(String input) {
  final chars = <String>[];
  for (final unit in input.codeUnits) {
    // ASCII whitespace (except vertical tab, 0x0B) and hyphens are
    // separators, not code characters.
    if (unit == 0x2D ||
        unit == 0x09 ||
        unit == 0x0A ||
        unit == 0x0C ||
        unit == 0x0D ||
        unit == 0x20) {
      continue;
    }
    if (unit > 0x7F) return null;
    var upper = unit;
    if (upper >= 0x61 && upper <= 0x7A) upper -= 0x20;
    final normalized = switch (upper) {
      0x4F => 0x30, // O -> 0
      0x49 || 0x4C => 0x31, // I, L -> 1
      _ => upper,
    };
    if (!_isCrockford(normalized)) return null;
    chars.add(String.fromCharCode(normalized));
  }
  if (chars.length != 8) return null;
  return formatInviteCode(chars.join());
}

bool _isCrockford(int unit) {
  if (unit >= 0x30 && unit <= 0x39) return true; // 0-9
  if (unit >= 0x41 && unit <= 0x48) return true; // A-H
  if (unit >= 0x4A && unit <= 0x4B) return true; // J-K
  if (unit >= 0x4D && unit <= 0x4E) return true; // M-N
  if (unit >= 0x50 && unit <= 0x54) return true; // P-T
  if (unit >= 0x56 && unit <= 0x5A) return true; // V-Z
  return false;
}

/// Builds the HTTPS join link for a canonical code.
///
/// The web app lives under `play.` with join links at `/j/<code>`
/// (see `docs/roadmap.md`); the apex domain is still open in #53, so the
/// host is injectable. Callers must pass the flavor's
/// `AppConfig.joinLinkBase` (#540): staging links resolve only on the
/// staging API, so a staging share built on the prod default sends
/// followers to a host where the code does not exist. The default stays
/// `play.dekki.games` for callers without a config (prod).
Uri joinLinkForCode(String canonicalCode, {Uri? base}) {
  final host = base ?? Uri.parse('https://play.dekki.games');
  return host.replace(pathSegments: ['j', canonicalCode]);
}
