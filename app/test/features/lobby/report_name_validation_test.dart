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
      // Cyrillic Komi de (U+0501, capital U+0500) in place of Latin d,
      // matching the server confusables table.
      expect(
        validateName(NameKind.displayName, '\u{501}ekki').rejection,
        NameRejection.confusable,
      );
      expect(
        validateName(NameKind.displayName, '\u{500}ekki').rejection,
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

    test('accented and compatibility spellings match the lists', () {
      // Mirrors the server test in crates/service/src/safety/names.rs
      // (PR #707): the matching skeleton NFKD-folds accented and
      // compatibility characters to their base letters, so an accented
      // or stylized spelling of a blocked or reserved word is rejected
      // client-side as on the server.
      expect(
        validateName(NameKind.displayName, 'f\u{fc}ck').rejection,
        NameRejection.blockedWord,
      );
      expect(
        validateName(NameKind.displayName, 'sh\u{ef}t').rejection,
        NameRejection.blockedWord,
      );
      expect(
        validateName(NameKind.displayName, '\u{e0}dmin').rejection,
        NameRejection.reservedWord,
      );
      expect(
        validateName(NameKind.displayName, 'adm\u{ef}n').rejection,
        NameRejection.reservedWord,
      );
      // Compatibility characters fold the same way: mathematical
      // bold, circled letters and the fi ligature.
      expect(
        validateName(
          NameKind.displayName,
          '\u{1d41a}\u{1d41d}\u{1d426}\u{1d422}\u{1d427}',
        ).rejection,
        NameRejection.reservedWord,
      );
      expect(
        validateName(
          NameKind.displayName,
          '\u{24d5}\u{24e4}\u{24d2}\u{24da}',
        ).rejection,
        NameRejection.blockedWord,
      );
      expect(
        validateName(NameKind.displayName, 'of\u{fb01}cial').rejection,
        NameRejection.reservedWord,
      );
      // A decomposed spelling folds the same: combining marks are
      // dropped from the skeleton, not treated as separators.
      expect(
        validateName(NameKind.displayName, 'fu\u{308}ck').rejection,
        NameRejection.blockedWord,
      );
      expect(
        validateName(NameKind.displayName, 'admi\u{308}n').rejection,
        NameRejection.reservedWord,
      );
      // Innocent accented and stylized names still pass; the fold
      // only affects list matching.
      expect(validateName(NameKind.displayName, 'Jos\u{e9}').isValid, isTrue);
      expect(
        validateName(
          NameKind.displayName,
          '\u{1d412}\u{1d41a}\u{1d426}',
        ).isValid,
        isTrue,
      );
      // The innocent-word exceptions still apply after folding.
      expect(
        validateName(NameKind.displayName, 'Sc\u{fc}nthorpe').isValid,
        isTrue,
      );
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

    test('reserved separator evasion is rejected', () {
      for (final name in [
        'a.d.m.i.n',
        'ad-min',
        'the a.d.m.i.n',
        's t a f f',
        'sup-port',
        'dek ki',
      ]) {
        expect(
          validateName(NameKind.displayName, name).rejection,
          NameRejection.reservedWord,
          reason: name,
        );
      }
      // Innocent words that merely contain a reserved word as a
      // substring of one token still pass.
      for (final name in [
        'Badminton',
        'Flagstaff',
        'Supporter',
        'Systematic',
      ]) {
        expect(
          validateName(NameKind.displayName, name).isValid,
          isTrue,
          reason: name,
        );
      }
    });

    test('repeated-letter evasion is rejected', () {
      // Stretching a letter must not break the list match.
      // Stretching a double letter (`niggger`, `assshole`) and
      // stretching both ways at once (`niiiggger`) are caught too.
      // `dekkki` contains `kkk`, so the blocked check wins over the
      // reserved `dekki` it also unstretches to.
      for (final name in [
        'fuuuck',
        'shiiit',
        'biiitch',
        'niiigger',
        'niggger',
        'assshole',
        'niiiggger',
        'dekkki',
      ]) {
        expect(
          validateName(NameKind.displayName, name).rejection,
          NameRejection.blockedWord,
          reason: name,
        );
      }
      for (final name in [
        'admiiin',
        'staaaff',
        'suppooort',
        'deeekki',
        'suppport',
        'stafff',
      ]) {
        expect(
          validateName(NameKind.displayName, name).rejection,
          NameRejection.reservedWord,
          reason: name,
        );
      }
      // Entries that are themselves a run still match.
      for (final name in ['xxx', 'kkk']) {
        expect(
          validateName(NameKind.displayName, name).rejection,
          NameRejection.blockedWord,
          reason: name,
        );
      }
      // Ordinary double letters and innocent stretched names pass.
      for (final name in [
        'Bookkeeper',
        'Mississippi',
        'Saaam',
        'Niger',
        'Scunthorpe',
      ]) {
        expect(
          validateName(NameKind.displayName, name).isValid,
          isTrue,
          reason: name,
        );
      }
    });

    test('digit-insertion evasion is rejected', () {
      // Digits with no leet letter (`2`, `6`, `9`) are separators in
      // the skeleton, so inserting one into a listed word, or
      // appending one to a reserved word, does not break the match.
      // Compatibility digits fold the same way (superscript two).
      for (final name in ['f2uck', 'f6uck', 'f9uck', 'sh2it', 'f\u{b2}uck']) {
        expect(
          validateName(NameKind.displayName, name).rejection,
          NameRejection.blockedWord,
          reason: name,
        );
      }
      for (final name in [
        'adm2in',
        'st6aff',
        'sup9port',
        'admin2',
        'dekki6',
        'support9',
        'system2',
      ]) {
        expect(
          validateName(NameKind.displayName, name).rejection,
          NameRejection.reservedWord,
          reason: name,
        );
      }
      // Ordinary names with digits pass; the innocent-word
      // exceptions still apply across a digit.
      for (final name in [
        'Player2',
        'Route66',
        'Catch22',
        'B2B',
        'Scun2thorpe',
      ]) {
        expect(
          validateName(NameKind.displayName, name).isValid,
          isTrue,
          reason: name,
        );
      }
      expect(
        validateName(NameKind.tableTitle, 'Holdem 2/5 night').isValid,
        isTrue,
      );
    });

    test('non-decomposing Latin spellings match the lists', () {
      // Latin letters with no NFKD decomposition fold to their
      // conventional transliteration, so substituting one for the
      // letter(s) it stands for does not break the list match.
      // Uppercase forms fold through lowercase first.
      for (final name in [
        'a\u{df}hole', // ß for ss
        'pu\u{df}y',
        'p\u{f8}rn', // ø for o
        'wh\u{f8}re',
        '\u{111}ick', // đ for d
        's\u{142}ut', // ł for l
        'b\u{131}tch', // dotless ı for i
        'sh\u{131}t',
        'bi\u{167}ch', // ŧ for t
        'w\u{127}ore', // ħ for h
        'cu\u{14b}t', // ŋ for n
        '\u{192}uck', // ƒ for f
        'A\u{1e9e}HOLE',
        'P\u{d8}RN',
      ]) {
        expect(
          validateName(NameKind.displayName, name).rejection,
          NameRejection.blockedWord,
          reason: name,
        );
      }
      for (final name in [
        'a\u{f0}min', // ð for d
        'adm\u{131}n',
        's\u{167}aff',
        'supp\u{f8}rt',
      ]) {
        expect(
          validateName(NameKind.displayName, name).rejection,
          NameRejection.reservedWord,
          reason: name,
        );
      }
      // Innocent names using those letters pass, stored as written.
      for (final name in [
        'Bj\u{f8}rn',
        '\u{141}ukasz',
        'Wei\u{df}',
        'S\u{f8}ren',
      ]) {
        expect(
          validateName(NameKind.displayName, name).name,
          name,
          reason: name,
        );
      }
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
