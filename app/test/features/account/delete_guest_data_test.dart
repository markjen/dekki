import 'package:dekki/features/account/delete_guest_data.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

void main() {
  group('GuestDataStore', () {
    test('clear removes only guest-scoped keys', () async {
      SharedPreferences.setMockInitialValues({
        'guest.display_name': 'Guest',
        'guest.reconnect': 'secret',
        'appearance': 'dark',
        'guestbook': 'not guest data',
      });
      final store = GuestDataStore();
      await store.clear();
      final preferences = await SharedPreferences.getInstance();
      expect(preferences.getKeys(), {'appearance', 'guestbook'});
    });

    test('clear on an empty store is a no-op', () async {
      SharedPreferences.setMockInitialValues({'appearance': 'dark'});
      final store = GuestDataStore();
      await store.clear();
      final preferences = await SharedPreferences.getInstance();
      expect(preferences.getKeys(), {'appearance'});
    });
  });
}
