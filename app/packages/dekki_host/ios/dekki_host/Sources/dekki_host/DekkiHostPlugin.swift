import Flutter
import UIKit

/// Registers the `dekki_host` method channel.
///
/// The host itself runs behind dart:ffi on iOS, so this plugin has no
/// behaviour: the channel exists so the Dart side has a stable plugin
/// registration, and any call is answered `notImplemented` (the Dart
/// side only calls the channel on Android). The host serves while the
/// app is in the foreground; iOS suspends it when the app backgrounds.
public class DekkiHostPlugin: NSObject, FlutterPlugin {
  public static func register(with registrar: FlutterPluginRegistrar) {
    let channel = FlutterMethodChannel(
      name: "dekki_host", binaryMessenger: registrar.messenger())
    let instance = DekkiHostPlugin()
    registrar.addMethodCallDelegate(instance, channel: channel)
  }

  public func handle(_ call: FlutterMethodCall, result: @escaping FlutterResult) {
    result(FlutterMethodNotImplemented)
  }
}
