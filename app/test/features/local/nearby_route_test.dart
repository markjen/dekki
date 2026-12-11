import 'package:dekki/features/local/nearby_route.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('Join nearby is offered on Android and iOS only', () {
    expect(
      nearbyJoinBuilder(platform: TargetPlatform.android, isWeb: false),
      isNotNull,
    );
    expect(
      nearbyJoinBuilder(platform: TargetPlatform.iOS, isWeb: false),
      isNotNull,
    );
    for (final platform in [
      TargetPlatform.macOS,
      TargetPlatform.linux,
      TargetPlatform.windows,
      TargetPlatform.fuchsia,
    ]) {
      expect(nearbyJoinBuilder(platform: platform, isWeb: false), isNull);
    }
    expect(
      nearbyJoinBuilder(platform: TargetPlatform.android, isWeb: true),
      isNull,
    );
  });

  test('offline Resume is offered on Android and iOS only', () {
    for (final platform in [TargetPlatform.android, TargetPlatform.iOS]) {
      final flows = nearbyFlows(platform: platform, isWeb: false);
      expect(flows, isNotNull);
      expect(flows!.resume, isNotNull);
    }
    for (final platform in [
      TargetPlatform.macOS,
      TargetPlatform.linux,
      TargetPlatform.windows,
      TargetPlatform.fuchsia,
    ]) {
      expect(nearbyFlows(platform: platform, isWeb: false), isNull);
    }
    expect(nearbyFlows(platform: TargetPlatform.android, isWeb: true), isNull);
  });

  test('Create → Nearby is offered on Android and iOS only', () {
    expect(
      nearbyCreateFlow(platform: TargetPlatform.android, isWeb: false),
      isNotNull,
    );
    expect(
      nearbyCreateFlow(platform: TargetPlatform.iOS, isWeb: false),
      isNotNull,
    );
    expect(
      nearbyCreateFlow(platform: TargetPlatform.linux, isWeb: false),
      isNull,
    );
    expect(nearbyCreateFlow(platform: TargetPlatform.iOS, isWeb: true), isNull);
  });
}
