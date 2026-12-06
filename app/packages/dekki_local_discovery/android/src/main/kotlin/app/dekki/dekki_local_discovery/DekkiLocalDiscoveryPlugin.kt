package app.dekki.dekki_local_discovery

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.net.wifi.WifiManager
import android.os.Handler
import android.os.Looper
import io.flutter.embedding.engine.plugins.FlutterPlugin
import io.flutter.plugin.common.EventChannel
import java.nio.charset.CharacterCodingException
import java.nio.charset.CodingErrorAction
import java.nio.ByteBuffer

/**
 * Browses DNS-SD with [NsdManager] and streams each resolved instance
 * to Dart over the `dekki_local_discovery/browse` event channel (#562).
 *
 * Listening starts discovery for the `serviceType` argument and holds
 * a Wi-Fi multicast lock (many devices drop inbound multicast without
 * one); cancelling stops discovery and releases the lock. Before API
 * 34 NsdManager resolves one service at a time, so found services are
 * queued and resolved in turn. Events are maps of `name`, `host`,
 * `port` and `txt` (UTF-8 values only); a discovery failure ends the
 * stream with an error code.
 */
class DekkiLocalDiscoveryPlugin : FlutterPlugin, EventChannel.StreamHandler {
    private lateinit var channel: EventChannel
    private lateinit var context: Context
    private val main = Handler(Looper.getMainLooper())

    private var sink: EventChannel.EventSink? = null
    private var nsd: NsdManager? = null
    private var discovery: NsdManager.DiscoveryListener? = null
    private var lock: WifiManager.MulticastLock? = null
    private val pending = ArrayDeque<NsdServiceInfo>()
    private var resolving = false

    override fun onAttachedToEngine(binding: FlutterPlugin.FlutterPluginBinding) {
        context = binding.applicationContext
        channel = EventChannel(binding.binaryMessenger, "dekki_local_discovery/browse")
        channel.setStreamHandler(this)
    }

    override fun onDetachedFromEngine(binding: FlutterPlugin.FlutterPluginBinding) {
        stop()
        channel.setStreamHandler(null)
    }

    override fun onListen(arguments: Any?, events: EventChannel.EventSink) {
        stop()
        val serviceType = (arguments as? Map<*, *>)?.get("serviceType") as? String
        if (serviceType.isNullOrEmpty()) {
            events.error("BAD_ARGUMENT", "serviceType is required", null)
            events.endOfStream()
            return
        }
        sink = events
        try {
            val wifi = context.applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
            lock = wifi.createMulticastLock("dekki_local_discovery").apply {
                setReferenceCounted(false)
                acquire()
            }
        } catch (e: SecurityException) {
            fail("PERMISSION_DENIED", e.message)
            return
        }
        val manager = context.getSystemService(Context.NSD_SERVICE) as NsdManager
        nsd = manager
        val listener = object : NsdManager.DiscoveryListener {
            override fun onDiscoveryStarted(serviceType: String) {}

            override fun onServiceFound(info: NsdServiceInfo) {
                main.post {
                    pending.addLast(info)
                    resolveNext()
                }
            }

            override fun onServiceLost(info: NsdServiceInfo) {}

            override fun onDiscoveryStopped(serviceType: String) {}

            override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) {
                main.post { fail("DISCOVERY_FAILED", "start failed: $errorCode") }
            }

            override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) {}
        }
        discovery = listener
        try {
            manager.discoverServices(serviceType, NsdManager.PROTOCOL_DNS_SD, listener)
        } catch (e: SecurityException) {
            discovery = null
            fail("PERMISSION_DENIED", e.message)
        } catch (e: IllegalArgumentException) {
            discovery = null
            fail("DISCOVERY_FAILED", e.message)
        }
    }

    override fun onCancel(arguments: Any?) {
        stop()
    }

    private fun resolveNext() {
        val manager = nsd ?: return
        if (resolving || sink == null) return
        val next = pending.removeFirstOrNull() ?: return
        resolving = true
        @Suppress("DEPRECATION")
        manager.resolveService(next, object : NsdManager.ResolveListener {
            override fun onResolveFailed(info: NsdServiceInfo, errorCode: Int) {
                main.post {
                    resolving = false
                    resolveNext()
                }
            }

            override fun onServiceResolved(info: NsdServiceInfo) {
                main.post {
                    resolving = false
                    emit(info)
                    resolveNext()
                }
            }
        })
    }

    private fun emit(info: NsdServiceInfo) {
        @Suppress("DEPRECATION")
        val host = info.host?.hostAddress ?: return
        val txt = HashMap<String, String>()
        for ((key, value) in info.attributes) {
            val text = value?.let(::decodeUtf8) ?: continue
            txt[key] = text
        }
        sink?.success(
            hashMapOf<String, Any>(
                "name" to info.serviceName,
                "host" to host.substringBefore('%'),
                "port" to info.port,
                "txt" to txt,
            ),
        )
    }

    private fun fail(code: String, message: String?) {
        val events = sink
        stop()
        events?.error(code, message, null)
        events?.endOfStream()
    }

    private fun stop() {
        val manager = nsd
        val listener = discovery
        discovery = null
        nsd = null
        if (manager != null && listener != null) {
            try {
                manager.stopServiceDiscovery(listener)
            } catch (_: IllegalArgumentException) {
                // Discovery never started; nothing to stop.
            }
        }
        pending.clear()
        resolving = false
        lock?.let { if (it.isHeld) it.release() }
        lock = null
        sink = null
    }

    private fun decodeUtf8(bytes: ByteArray): String? = try {
        Charsets.UTF_8.newDecoder()
            .onMalformedInput(CodingErrorAction.REPORT)
            .onUnmappableCharacter(CodingErrorAction.REPORT)
            .decode(ByteBuffer.wrap(bytes))
            .toString()
    } catch (_: CharacterCodingException) {
        null
    }
}
