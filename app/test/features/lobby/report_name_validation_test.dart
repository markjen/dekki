import 'package:dekki/features/lobby/report_name_validation.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  group('validateName', () {
    test('plain names pass and trim', () {
      expect(validateName(NameKind.displayName, '  Sam  ').name, 'Sam');
      expect(
        validateName(NameKind.tableTitle, "Friday night Hold'em").name,
        "Friday night Hold'em",
      );
      // A name wholly in Cyrillic is not a spoof.
      expect(validateName(NameKind.displayName, 'Алексей').isValid, isTrue);
      // Emoji and CJK are fine.
      expect(validateName(NameKind.displayName, '龍🐉').isValid, isTrue);
    });

    test('empty and too long are rejected', () {
      expect(
        validateName(NameKind.displayName, '   ').rejection,
        NameRejection.empty,
      );
      expect(
        validateName(NameKind.displayName, '').rejection,
        NameRejection.empty,
      );
      expect(
        validateName(NameKind.displayName, 'a' * 33).rejection,
        NameRejection.tooLong,
      );
      expect(validateName(NameKind.tableTitle, 'a' * 64).isValid, isTrue);
    });

    test('invisible characters are rejected', () {
      expect(
        validateName(NameKind.displayName, 'Sam​').rejection,
        NameRejection.invalidCharacter,
      );
      expect(
        validateName(NameKind.displayName, 'Sa\tm').rejection,
        NameRejection.invalidCharacter,
      );
    });

    test('format characters are rejected', () {
      // Every Cf codepoint outside the zero-width/bidi-embedding ranges:
      // bidi isolates, tag characters, and the script-specific format
      // marks. None has a visible glyph in a name, so each is only
      // usable to spoof or hide text. Mirrors the server test in
      // crates/service/src/safety/names.rs (PR #695).
      for (final rune in <int>[
        0x00ad, // soft hyphen
        0x0600, // Arabic number sign
        0x0605, // Arabic number mark above
        0x061c, // Arabic letter mark (bidi mark)
        0x06dd, // Arabic end of ayah
        0x070f, // Syriac abbreviation mark
        0x0890, // Arabic pound mark above
        0x0891, // Arabic piastre mark above
        0x08e2, // Arabic disputed end of ayah
        0x180e, // Mongolian vowel separator
        0x2066, // left-to-right isolate
        0x2067, // right-to-left isolate
        0x2068, // first strong isolate
        0x2069, // pop directional isolate
        0x206a, // inhibit symmetric swapping (deprecated)
        0x206f, // nominal digit shapes (deprecated)
        0xfff9, // interlinear annotation anchor
        0xfffb, // interlinear annotation terminator
        0x110bd, // Kaithi number sign
        0x110cd, // Kaithi number sign above
        0x13430, // Egyptian hieroglyph vertical joiner
        0x1343f, // Egyptian hieroglyph end walled enclosure
        0x1bca0, // shorthand format letter overlap
        0x1bca3, // shorthand format up step
        0x1d173, // musical symbol begin beam
        0x1d17a, // musical symbol end phrase
        0xe0001, // language tag
        0xe0020, // tag space
        0xe0041, // tag Latin capital letter A
        0xe007f, // cancel tag
      ]) {
        expect(
          validateName(
            NameKind.displayName,
            'Sa${String.fromCharCode(rune)}m',
          ).rejection,
          NameRejection.invalidCharacter,
          reason:
              'U+${rune.toRadixString(16).toUpperCase().padLeft(4, '0')} '
              'must be rejected',
        );
      }
      // Ordinary RTL names and emoji presentation selectors are not
      // format characters and stay valid.
      expect(validateName(NameKind.displayName, 'ليلى').isValid, isTrue);
      expect(validateName(NameKind.displayName, 'שלום').isValid, isTrue);
      expect(
        validateName(NameKind.displayName, 'Sam\u{2764}\u{fe0f}').isValid,
        isTrue,
      );
    });

    test('mixed-script spoofs are rejected', () {
      // Cyrillic А (U+0410) in place of Latin A.
      expect(
        validateName(NameKind.displayName, 'Аdmin').rejection,
        NameRejection.confusable,
      );
      // Greek ο (U+03BF) in place of Latin o.
      expect(
        validateName(NameKind.displayName, 'Bοb').rejection,
        NameRejection.confusable,
      );
      // Fullwidth Latin (U+FF33).
      expect(
        validateName(NameKind.displayName, 'Ｓam').rejection,
        NameRejection.confusable,
      );
    });

    test('blocklist matches tokens, leet and evasion', () {
      for (final bad in <String>[
        'fuck',
        'f.u.c.k',
        'fvck',
        'sh1t',
        'fuckyou',
        'youfuck',
        'motherfucker',
      ]) {
        expect(
          validateName(NameKind.displayName, bad).rejection,
          NameRejection.blockedWord,
          reason: bad,
        );
      }
    });

    test('innocent words containing blocked terms pass', () {
      expect(
        validateName(NameKind.tableTitle, 'Scunthorpe game night').isValid,
        isTrue,
      );
      expect(validateName(NameKind.displayName, 'Dickens').isValid, isTrue);
      expect(validateName(NameKind.displayName, 'Dickinson').isValid, isTrue);
      expect(validateName(NameKind.displayName, 'Cockburn').isValid, isTrue);
      // The exception still covers a longer innocent word built on it.
      expect(validateName(NameKind.displayName, 'Dickensian').isValid, isTrue);
    });

    test('innocent exception does not cover a second blocked term', () {
      // An exception word elsewhere in the name must not exempt a
      // separate, separator-evading occurrence of the blocked term.
      expect(
        validateName(NameKind.tableTitle, 'Scunthorpe c.u.n.t').rejection,
        NameRejection.blockedWord,
      );
      expect(
        validateName(NameKind.displayName, 'Dickens d.i.c.k').rejection,
        NameRejection.blockedWord,
      );
    });

    test('reserved words are rejected', () {
      expect(
        validateName(NameKind.displayName, 'admin').rejection,
        NameRejection.reservedWord,
      );
      expect(
        validateName(NameKind.displayName, 'Dekki Support').rejection,
        NameRejection.reservedWord,
      );
      expect(
        validateName(NameKind.displayName, 'moderator').rejection,
        NameRejection.reservedWord,
      );
    });

    test('rejection codes match the server', () {
      expect(NameRejection.empty.code, 'empty');
      expect(NameRejection.tooLong.code, 'too_long');
      expect(NameRejection.invalidCharacter.code, 'invalid_character');
      expect(NameRejection.confusable.code, 'confusable');
      expect(NameRejection.blockedWord.code, 'blocked_word');
      expect(NameRejection.reservedWord.code, 'reserved_word');
      expect(NameKind.displayName.code, 'display_name');
      expect(NameKind.tableTitle.code, 'table_title');
    });
  });
}
