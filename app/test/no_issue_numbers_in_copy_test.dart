// Guards #542: player-facing copy must not cite GitHub issue numbers.
// Issue references belong in comments, never in string literals that
// can reach the screen.
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

/// A single- or double-quoted literal on one line that contains `#<digits>`.
final _issueRefInLiteral = RegExp(r'''(['"])(?:(?!\1).)*#\d+(?:(?!\1).)*\1''');

/// Strips a trailing `// ...` comment, ignoring `//` inside quotes.
String _codeOnly(String line) {
  String? quote;
  for (var i = 0; i < line.length; i++) {
    final c = line[i];
    if (quote != null) {
      if (c == r'\') {
        i++;
      } else if (c == quote) {
        quote = null;
      }
    } else if (c == "'" || c == '"') {
      quote = c;
    } else if (c == '/' && i + 1 < line.length && line[i + 1] == '/') {
      return line.substring(0, i);
    }
  }
  return line;
}

List<String> findIssueRefs(String path, String source) {
  final hits = <String>[];
  final lines = source.split('\n');
  for (var i = 0; i < lines.length; i++) {
    final code = _codeOnly(lines[i]);
    if (_issueRefInLiteral.hasMatch(code)) {
      hits.add('$path:${i + 1}: ${lines[i].trim()}');
    }
  }
  return hits;
}

void main() {
  test('the detector flags literals and ignores comments', () {
    expect(findIssueRefs('a', "  'Arrives with #31.',"), isNotEmpty);
    expect(findIssueRefs('a', '  "Lobby (#87)"'), isNotEmpty);
    expect(findIssueRefs('a', '  // The lobby is #87.'), isEmpty);
    expect(findIssueRefs('a', '  /// Report a name (#71).'), isEmpty);
    expect(findIssueRefs('a', "  'Choose Online.', // #31"), isEmpty);
    expect(findIssueRefs('a', "  color: '#fff',"), isEmpty);
  });

  test('no feature string literal cites an issue number (#542)', () {
    final hits = <String>[];
    final files = Directory('lib/features')
        .listSync(recursive: true)
        .whereType<File>()
        .where((f) => f.path.endsWith('.dart'));
    for (final file in files) {
      hits.addAll(findIssueRefs(file.path, file.readAsStringSync()));
    }
    expect(hits, isEmpty, reason: hits.join('\n'));
  });
}
