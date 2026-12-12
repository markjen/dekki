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
