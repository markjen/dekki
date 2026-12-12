/// Client-side mirror of the server name rules (#71).
///
/// Validates display names and table titles as the user types, so the
/// create/join sheets can show the same rejection the server would
/// return. The server is authoritative: it trims, NFC-normalizes and
/// re-checks every name, and the wire carries the rejection in
/// `ErrorInfo` metadata (`name_kind`, `name_reason`).
///
/// Dart has no Unicode normalization API, so this mirror cannot check
/// NFC: a name that passes here may still be canonicalized by the server
/// (visually identical). The matching skeleton's NFKD folding is
/// mirrored through the generated table in
/// `report_name_fold_table.dart`. Keep the tables and limits in sync
/// with `crates/service/src/safety/names.rs`; the Rust tests are the
/// reference, and the tests beside this file mirror them.
library;

import 'report_name_fold_table.dart';

/// Which kind of name is being validated; the limits differ.
enum NameKind {
  /// A member's display name.
  displayName,

  /// A table title.
  tableTitle,
}

/// The length limit and wire code for a [NameKind].
extension NameKindRules on NameKind {
  /// The length limit for this kind, in characters.
  int get maxChars => switch (this) {
    NameKind.displayName => 32,
    NameKind.tableTitle => 64,
  };

  /// The `name_kind` value carried in `ErrorInfo` metadata.
  String get code => switch (this) {
    NameKind.displayName => 'display_name',
    NameKind.tableTitle => 'table_title',
  };
}

/// Why a name was rejected. The codes match the server exactly.
enum NameRejection {
  /// Empty, or only whitespace.
  empty,

  /// Longer than the kind's limit.
  tooLong,

  /// Contains a control, format, separator or zero-width character.
  invalidCharacter,

  /// Fullwidth Latin, or ASCII letters mixed with lookalike letters
  /// from another script.
  confusable,

  /// Matches an entry in the blocklist.
  blockedWord,

  /// Impersonates the product or a staff role.
  reservedWord,
}

/// The stable `name_reason` code for a [NameRejection].
extension NameRejectionCode on NameRejection {
  String get code => switch (this) {
    NameRejection.empty => 'empty',
    NameRejection.tooLong => 'too_long',
    NameRejection.invalidCharacter => 'invalid_character',
    NameRejection.confusable => 'confusable',
    NameRejection.blockedWord => 'blocked_word',
    NameRejection.reservedWord => 'reserved_word',
  };
}

/// The outcome of [validateName]: either the trimmed name to store, or
/// the reason it was rejected.
final class NameValidation {
  const NameValidation.valid(this.name) : rejection = null;

  const NameValidation.invalid(this.rejection) : name = null;

  /// The trimmed name, when valid.
  final String? name;

  /// Why the name was rejected, when invalid.
  final NameRejection? rejection;

  /// Whether the name passed validation.
  bool get isValid => rejection == null;
}

/// Validate [raw] as a name of [kind].
///
/// Returns the stored form: trimmed. (The server additionally
/// NFC-normalizes; see the file docs.)
NameValidation validateName(NameKind kind, String raw) {
  final trimmed = raw.trim();
  if (trimmed.isEmpty) {
    return const NameValidation.invalid(NameRejection.empty);
  }
  if (trimmed.runes.length > kind.maxChars) {
    return const NameValidation.invalid(NameRejection.tooLong);
  }
  if (trimmed.runes.any(_isDisallowedRune)) {
    return const NameValidation.invalid(NameRejection.invalidCharacter);
  }
  if (_hasConfusable(trimmed)) {
    return const NameValidation.invalid(NameRejection.confusable);
  }
  final skeleton = _skeleton(trimmed);
  // Repeated-letter evasion (`fuuuck`, `admiiin`) breaks the plain
  // skeleton match, so the lists are also matched against unstretched
  // variants of the skeleton (see `_collapseVariants`). The plain
  // skeleton is checked too, so entries that are themselves a run
  // (`xxx`, `kkk`) keep matching. Mirrors `validate_name` in
  // `crates/service/src/safety/names.rs`.
  final variants = _collapseVariants(skeleton);
  if (_containsBlockedWord(skeleton) || variants.any(_containsBlockedWord)) {
    return const NameValidation.invalid(NameRejection.blockedWord);
  }
  if (_containsReservedWord(skeleton) || variants.any(_containsReservedWord)) {
    return const NameValidation.invalid(NameRejection.reservedWord);
  }
  return NameValidation.valid(trimmed);
}

/// The inline message for a [NameRejection] on a name of [kind] — the
/// same wording Create table shows, so join shows the same rejection
/// the server would return.
String nameRejectionMessage(NameKind kind, NameRejection rejection) {
  final noun = kind == NameKind.tableTitle ? 'table name' : 'display name';
  return switch (rejection) {
    NameRejection.empty => 'Enter a $noun.',
    NameRejection.tooLong => 'Keep it under ${kind.maxChars} characters.',
    NameRejection.invalidCharacter => 'Remove invisible or control characters.',
    NameRejection.confusable =>
      'Mixing lookalike letters from another alphabet isn\u2019t allowed.',
    NameRejection.blockedWord => 'That word isn\u2019t allowed in a $noun.',
    NameRejection.reservedWord =>
      'That name looks like Dekki or support \u2014 pick another.',
  };
}

/// Control, format, line/paragraph-separator and zero-width characters.
/// The first two ranges cover Cc; the rest cover every Cf codepoint
/// (including bidi controls/isolates, tag characters and the byte-order
/// mark) plus Zl/Zp. None of these has a visible glyph in a name, so
/// each is only usable to spoof or hide text. Keep in sync with the
/// server ranges in `crates/service/src/safety/names.rs`.
bool _isDisallowedRune(int rune) {
  return rune < 0x20 ||
      (rune >= 0x7f && rune <= 0x9f) ||
      rune == 0x00ad || // soft hyphen
      (rune >= 0x0600 && rune <= 0x0605) || // Arabic number signs/marks
      rune == 0x061c || // Arabic letter mark (bidi mark)
      rune == 0x06dd || // Arabic end of ayah
      rune == 0x070f || // Syriac abbreviation mark
      (rune >= 0x0890 && rune <= 0x0891) || // Arabic pound/piastre marks
      rune == 0x08e2 || // Arabic disputed end of ayah
      rune == 0x180e || // Mongolian vowel separator
      (rune >= 0x200b && rune <= 0x200f) || // zero-width, LRM/RLM
      (rune >= 0x2028 && rune <= 0x202e) || // Zl/Zp, bidi controls
      (rune >= 0x2060 && rune <= 0x2064) || // word joiner, invisible ops
      (rune >= 0x2066 && rune <= 0x206f) || // bidi isolates, deprecated
      rune == 0xfeff || // byte-order mark
      (rune >= 0xfff9 && rune <= 0xfffb) || // interlinear annotation
      rune == 0x110bd || // Kaithi number sign
      rune == 0x110cd || // Kaithi number sign above
      (rune >= 0x13430 && rune <= 0x1343f) || // hieroglyph format ctrls
      (rune >= 0x1bca0 && rune <= 0x1bca3) || // shorthand format ctrls
      (rune >= 0x1d173 && rune <= 0x1d17a) || // musical format ctrls
      rune == 0xe0001 || // language tag
      (rune >= 0xe0020 && rune <= 0xe007f); // tag characters
}

/// Lookalike letters that a spoof name borrows from another script, each
/// mapped to the ASCII letter it imitates. Keep in sync with the server.
const Map<int, String> _confusables = <int, String>{
  // Cyrillic.
  0x430: 'a', // а
  0x435: 'e', // е
  0x43e: 'o', // о
  0x440: 'p', // р
  0x441: 'c', // с
  0x445: 'x', // х
  0x443: 'y', // у
  0x456: 'i', // і
  0x458: 'j', // ј
  0x455: 's', // ѕ
  0x4bb: 'h', // һ
  0x501: 'd', // ԁ
  0x43a: 'k', // к
  0x43c: 'm', // м
  0x43d: 'h', // н
  0x442: 't', // т
  0x432: 'b', // в
  // Greek.
  0x3b1: 'a', // α
  0x3b5: 'e', // ε
  0x3b9: 'i', // ι
  0x3ba: 'k', // κ
  0x3bd: 'v', // ν
  0x3bf: 'o', // ο
  0x3c1: 'p', // ρ
  0x3c4: 't', // τ
  0x3c7: 'x', // χ
  0x3c5: 'u', // υ
  0x3b7: 'n', // η
  0x3bc: 'u', // μ
  0x3c9: 'w', // ω
  0x3f2: 'c', // ϲ
};

/// Leetspeak substitutions folded only for blocklist matching.
const Map<int, String> _leet = <int, String>{
  0x30: 'o', // 0
  0x31: 'i', // 1
  0x33: 'e', // 3
  0x34: 'a', // 4
  0x35: 's', // 5
  0x37: 't', // 7
  0x38: 'b', // 8
  0x40: 'a', // @
  0x24: 's', // $
  0x21: 'i', // !
  0x76: 'u', // v
};

/// Latin letters with no NFKD decomposition, folded to their
/// conventional ASCII transliteration for blocklist matching, so
/// substituting one (`aßhole`, `pørn`, `đick`, `admın`) does not
/// break the list match. Lowercase runes only; the skeleton
/// lowercases before folding. Keep in sync with the server.
const Map<int, String> _latinFolds = <int, String>{
  0xdf: 'ss', // ß
  0xe6: 'ae', // æ
  0x153: 'oe', // œ
  0xfe: 'th', // þ
  0xf8: 'o', // ø
  0x111: 'd', // đ
  0xf0: 'd', // ð
  0x142: 'l', // ł
  0x127: 'h', // ħ
  0x167: 't', // ŧ
  0x131: 'i', // ı
  0x14b: 'n', // ŋ
  0x192: 'f', // ƒ
  0x138: 'k', // ĸ
};

/// Terms that may not appear in a display name or table title.
/// Keep in sync with the server blocklist.
const List<String> _blockedWords = <String>[
  'arsehole',
  'asshole',
  'bastard',
  'bitch',
  'bollocks',
  'chink',
  'cock',
  'cunt',
  'dick',
  'dyke',
  'faggot',
  'fuck',
  'gook',
  'hitler',
  'isis',
  'kike',
  'kkk',
  'nazi',
  'nigga',
  'nigger',
  'porn',
  'pussy',
  'raghead',
  'retard',
  'shit',
  'slut',
  'spic',
  'towelhead',
  'tranny',
  'wank',
  'wetback',
  'whore',
  'xxx',
];

/// Words a display name may not impersonate: the product, its staff roles
/// and generic authority names.
const List<String> _reservedWords = <String>[
  'admin',
  'administrator',
  'dekki',
  'moderator',
  'official',
  'staff',
  'support',
  'system',
];

/// Innocent words that contain a blocked term. A compacted-skeleton
/// match is ignored when the matched term sits inside one of these.
const List<String> _compactedExceptions = <String>[
  'cockburn',
  'dickens',
  'dickinson',
  'scunthorpe',
];

/// Whether the name spoofs ASCII: fullwidth Latin anywhere, or ASCII
/// letters mixed with lookalike letters from another script.
bool _hasConfusable(String name) {
  var hasAsciiLetter = false;
  var hasLookalike = false;
  for (final rune in name.runes) {
    if (rune >= 0xff01 && rune <= 0xff5e) {
      return true;
    }
    if (rune >= 0x41 && rune <= 0x5a || rune >= 0x61 && rune <= 0x7a) {
      hasAsciiLetter = true;
    } else {
      final lower = String.fromCharCode(rune).toLowerCase();
      if (lower.runes.length == 1 &&
          _confusables.containsKey(lower.runes.first)) {
        hasLookalike = true;
      }
    }
  }
  return hasAsciiLetter && hasLookalike;
}

/// The matching skeleton: NFKD-folded (through the generated table in
/// `report_name_fold_table.dart`, combining marks dropped), lowercase,
/// confusables, leet and non-decomposing Latin letters folded to ASCII
/// letters, every other character
/// a separator — including the digits with no leet letter (`2`, `6`,
/// `9`), so digit insertion (`f2uck`, `adm2in`) and digit suffixes
/// (`admin2`) are separator evasion, which the list matching already
/// catches. Used for blocklist and reserved-word matching only, never
/// stored. Mirrors `skeleton` in `crates/service/src/safety/names.rs`.
String _skeleton(String name) {
  final out = StringBuffer();
  for (final rune in name.runes) {
    final tableFolded = foldedNameSkeletonRune(rune);
    if (tableFolded != null) {
      out.write(tableFolded);
      continue;
    }
    final lower = String.fromCharCode(rune).toLowerCase();
    final folded = lower.runes.length == 1 ? lower.runes.first : rune;
    final confusable = _confusables[folded];
    if (confusable != null) {
      out.write(confusable);
      continue;
    }
    final leet = _leet[folded];
    if (leet != null) {
      out.write(leet);
      continue;
    }
    final latinFold = _latinFolds[folded];
    if (latinFold != null) {
      out.write(latinFold);
      continue;
    }
    if (folded >= 0x61 && folded <= 0x7a) {
      out.writeCharCode(folded);
      continue;
    }
    out.write(' ');
  }
  return out.toString();
}

/// Unstretched variants of the skeleton: every run of 3+ identical
/// characters may have stretched a single letter (`fuuuck` -> `fuck`)
/// or a double letter (`niggger`, `stafff`), so each such run collapses
/// to one or to two and every combination is a variant. Runs of two are
/// left alone: double letters are ordinary spelling (`bookkeeper`), and
/// collapsing them would create false matches (squeezed `nigger` is
/// `niger`, which passes). Matching only, never stored. Mirrors
/// `collapse_variants` in `crates/service/src/safety/names.rs`.
///
/// With more than six stretched runs the combinations would multiply
/// past 64, so only the two uniform variants (every run to one, every
/// run to two) are returned; that still catches a name stretched the
/// same way throughout. Returns no variants when nothing is stretched.
List<String> _collapseVariants(String skeleton) {
  final runs = <(String, int)>[];
  for (var i = 0; i < skeleton.length; i++) {
    if (runs.isNotEmpty && runs.last.$1 == skeleton[i]) {
      runs[runs.length - 1] = (skeleton[i], runs.last.$2 + 1);
    } else {
      runs.add((skeleton[i], 1));
    }
  }
  final stretched = runs.where((run) => run.$2 >= 3).length;
  if (stretched == 0) {
    return const [];
  }
  String build(int Function(int count) keepFor) {
    final out = StringBuffer();
    for (final (char, count) in runs) {
      for (var k = 0; k < keepFor(count); k++) {
        out.write(char);
      }
    }
    return out.toString();
  }

  if (stretched > 6) {
    return [
      build((count) => count >= 3 ? 1 : count),
      build((count) => count >= 3 ? 2 : count),
    ];
  }
  var variants = [''];
  for (final (char, count) in runs) {
    final keeps = count >= 3 ? const [1, 2] : [count];
    variants = [
      for (final prefix in variants)
        for (final keep in keeps) prefix + char * keep,
    ];
  }
  return variants;
}

/// Tokens of the skeleton: maximal runs of ASCII letters and digits.
Iterable<String> _tokens(String skeleton) {
  return skeleton.split(' ').where((token) => token.isNotEmpty);
}

/// Whether any token is a blocked word, or a blocked word appears in the
/// compacted skeleton (separator evasion / concatenation), unless the
/// match sits inside a known innocent word.
bool _containsBlockedWord(String skeleton) {
  if (_tokens(skeleton).any(_blockedWords.contains)) {
    return true;
  }
  final compacted = skeleton.replaceAll(' ', '');
  // An exception exempts only the occurrences that sit inside it:
  // `scunthorpe` covers its own embedded term, but must not also
  // exempt a second occurrence elsewhere (`Scunthorpe c.u.n.t`).
  // The compacted skeleton is ASCII, so offsets are exact.
  final exceptionSpans = <(int, int)>[
    for (final exception in _compactedExceptions)
      for (final start in _occurrenceStarts(compacted, exception))
        (start, start + exception.length),
  ];
  return _blockedWords.any(
    (word) => _occurrenceStarts(compacted, word).any(
      (start) => !exceptionSpans.any(
        (span) => span.$1 <= start && start + word.length <= span.$2,
      ),
    ),
  );
}

/// Every start offset of [needle] in [haystack], including overlapping
/// occurrences.
Iterable<int> _occurrenceStarts(String haystack, String needle) sync* {
  for (var start = 0; start + needle.length <= haystack.length; start++) {
    if (haystack.startsWith(needle, start)) {
      yield start;
    }
  }
}

/// Whether any token is a reserved word, or consecutive tokens join
/// to spell one (separator evasion: `a.d.m.i.n`, `ad-min`). Joining
/// stops at token boundaries, so innocent words that merely contain a
/// reserved word inside one token (`badminton`, `flagstaff`) pass.
/// Mirrors `contains_reserved_word` in `crates/service/src/safety/names.rs`.
bool _containsReservedWord(String skeleton) {
  final tokens = _tokens(skeleton).toList();
  final longest = _reservedWords.fold(0, (max, word) {
    return word.length > max ? word.length : max;
  });
  for (var start = 0; start < tokens.length; start++) {
    final joined = StringBuffer();
    for (var end = start; end < tokens.length; end++) {
      joined.write(tokens[end]);
      if (joined.length > longest) break;
      if (_reservedWords.contains(joined.toString())) return true;
    }
  }
  return false;
}
