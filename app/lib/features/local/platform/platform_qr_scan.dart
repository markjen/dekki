/// The camera QR scanner behind [LocalQrScan] (#562).
///
/// Uses `mobile_scanner`: AVFoundation and Vision on iOS, CameraX and
/// the unbundled ML Kit barcode model on Android (the model comes from
/// Play services, so it adds nothing to the APK). The scanner only
/// returns the raw string; [LocalPairQrPayload.decode] validates it.
///
/// A camera refusal throws [LocalQrCameraDenied]; any other scanner
/// error (no camera, no Play services, unsupported device) is thrown
/// as [LocalQrScanUnavailable]. Both fall back to the typed code.
library;

import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:mobile_scanner/mobile_scanner.dart';

import '../nearby_join_page.dart';

/// Thrown when the device has no usable scanner.
final class LocalQrScanUnavailable implements Exception {
  /// Creates the error with what the scanner reported.
  const LocalQrScanUnavailable(this.message);

  /// What the scanner reported.
  final String message;

  @override
  String toString() => 'LocalQrScanUnavailable: $message';
}

/// Opens the full-screen camera scanner and returns the first QR
/// string it reads, or null when the player closes it.
Future<String?> scanLocalPairQr(BuildContext context) async {
  final result = await Navigator.of(context).push<_ScanResult>(
    MaterialPageRoute(builder: (_) => const _QrScannerPage()),
  );
  return switch (result) {
    null => null,
    _Scanned(:final value) => value,
    _Failed(denied: true) => throw const LocalQrCameraDenied(),
    _Failed(:final message) => throw LocalQrScanUnavailable(message),
  };
}

sealed class _ScanResult {
  const _ScanResult();
}

final class _Scanned extends _ScanResult {
  const _Scanned(this.value);
  final String value;
}

final class _Failed extends _ScanResult {
  const _Failed({required this.denied, required this.message});
  final bool denied;
  final String message;
}

class _QrScannerPage extends StatefulWidget {
  const _QrScannerPage();

  @override
  State<_QrScannerPage> createState() => _QrScannerPageState();
}

class _QrScannerPageState extends State<_QrScannerPage> {
  final _controller = MobileScannerController(
    formats: const [BarcodeFormat.qrCode],
  );
  bool _done = false;

  @override
  void dispose() {
    // MobileScannerController.dispose is async; the page is gone either way.
    unawaited(_controller.dispose());
    super.dispose();
  }

  void _finish(_ScanResult result) {
    if (_done || !mounted) return;
    _done = true;
    Navigator.of(context).pop(result);
  }

  void _onDetect(BarcodeCapture capture) {
    for (final barcode in capture.barcodes) {
      final value = barcode.rawValue;
      if (value != null && value.isNotEmpty) {
        _finish(_Scanned(value));
        return;
      }
    }
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(title: const Text('Scan the host code')),
    body: MobileScanner(
      controller: _controller,
      onDetect: _onDetect,
      errorBuilder: (context, error) {
        // Leave the scanner after this frame; popping during build is not
        // allowed.
        WidgetsBinding.instance.addPostFrameCallback(
          (_) => _finish(
            _Failed(
              denied:
                  error.errorCode == MobileScannerErrorCode.permissionDenied,
              message: error.errorCode.name,
            ),
          ),
        );
        return const SizedBox.shrink();
      },
    ),
  );
}
