package app.dekki.dekki_host

import android.content.Context
import android.os.Build
import io.flutter.embedding.engine.plugins.FlutterPlugin
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import io.flutter.plugin.common.MethodChannel.MethodCallHandler
import io.flutter.plugin.common.MethodChannel.Result

/**
 * Method-channel bridge for the embedded Dekki host.
 *
 * The Rust host itself runs behind dart:ffi (see `DekkiHost` in Dart);
 * this plugin only owns the Android foreground service that keeps the
 * host process alive while the app is in the foreground. The Dart side
 * calls `startForeground` after the FFI host is serving, and
 * `stopForeground` before stopping it, so a failed service start
 * tears the host down instead of leaving a half-started host behind.
 */
class DekkiHostPlugin : FlutterPlugin, MethodCallHandler {
    private lateinit var channel: MethodChannel
    private lateinit var context: Context

    override fun onAttachedToEngine(binding: FlutterPlugin.FlutterPluginBinding) {
        context = binding.applicationContext
        channel = MethodChannel(binding.binaryMessenger, "dekki_host")
        channel.setMethodCallHandler(this)
    }

    override fun onMethodCall(call: MethodCall, result: Result) {
        when (call.method) {
            "startForeground" -> {
                try {
                    val intent = DekkiHostService.intent(context)
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                        context.startForegroundService(intent)
                    } else {
                        context.startService(intent)
                    }
                    result.success(null)
                } catch (e: Exception) {
                    result.error("START_FAILED", e.message, null)
                }
            }
            "stopForeground" -> {
                context.stopService(DekkiHostService.intent(context))
                result.success(null)
            }
            else -> result.notImplemented()
        }
    }

    override fun onDetachedFromEngine(binding: FlutterPlugin.FlutterPluginBinding) {
        channel.setMethodCallHandler(null)
    }
}
