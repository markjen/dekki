import Flutter
import Network
import UIKit

/// Browses DNS-SD with `NWBrowser` and streams each resolved instance
/// to Dart over the `dekki_local_discovery/browse` event channel (#562).
///
/// Listening starts a Bonjour browse (with TXT records) for the
/// `serviceType` argument. Each result is resolved to an address and
/// port by opening a short-lived UDP connection to the service
/// endpoint, which resolves it without sending anything, and reading
/// the remote endpoint. A refused local-network permission
/// (`kDNSServiceErr_PolicyDenied`) ends the stream with
/// `PERMISSION_DENIED`. The app's Info.plist must list the service type
/// under `NSBonjourServices` and carry `NSLocalNetworkUsageDescription`.
public class DekkiLocalDiscoveryPlugin: NSObject, FlutterPlugin, FlutterStreamHandler {
  private var browser: NWBrowser?
  private var resolvers: [NWConnection] = []
  private var sink: FlutterEventSink?

  public static func register(with registrar: FlutterPluginRegistrar) {
    let channel = FlutterEventChannel(
      name: "dekki_local_discovery/browse", binaryMessenger: registrar.messenger())
    channel.setStreamHandler(DekkiLocalDiscoveryPlugin())
  }

  public func onListen(withArguments arguments: Any?, eventSink events: @escaping FlutterEventSink)
    -> FlutterError?
  {
    stop()
    guard let args = arguments as? [String: Any],
      let serviceType = args["serviceType"] as? String, !serviceType.isEmpty
    else {
      return FlutterError(code: "BAD_ARGUMENT", message: "serviceType is required", details: nil)
    }
    sink = events
    let parameters = NWParameters()
    parameters.includePeerToPeer = false
    let browser = NWBrowser(
      for: .bonjourWithTXTRecord(type: serviceType, domain: nil), using: parameters)
    browser.stateUpdateHandler = { [weak self] state in
      switch state {
      case .failed(let error):
        self?.fail(error)
      case .waiting(let error):
        if Self.isPolicyDenied(error) { self?.fail(error) }
      default:
        break
      }
    }
    browser.browseResultsChangedHandler = { [weak self] _, changes in
      for change in changes {
        if case .added(let result) = change { self?.resolve(result) }
      }
    }
    self.browser = browser
    browser.start(queue: .main)
    return nil
  }

  public func onCancel(withArguments arguments: Any?) -> FlutterError? {
    stop()
    return nil
  }

  private func resolve(_ result: NWBrowser.Result) {
    guard case .service(let name, _, _, _) = result.endpoint else { return }
    var txt: [String: String] = [:]
    if case .bonjour(let record) = result.metadata {
      for (key, entry) in record {
        if case .string(let value) = entry { txt[key] = value }
      }
    }
    let connection = NWConnection(to: result.endpoint, using: .udp)
    connection.stateUpdateHandler = { [weak self, weak connection] state in
      guard let self = self, let connection = connection else { return }
      switch state {
      case .ready:
        if case .hostPort(let host, let port) = connection.currentPath?.remoteEndpoint {
          self.emit(name: name, host: host, port: Int(port.rawValue), txt: txt)
        }
        self.finish(connection)
      case .failed, .cancelled:
        self.finish(connection)
      default:
        break
      }
    }
    resolvers.append(connection)
    connection.start(queue: .main)
  }

  private func emit(name: String, host: NWEndpoint.Host, port: Int, txt: [String: String]) {
    let address: String
    switch host {
    case .ipv4(let v4):
      address = "\(v4)"
    case .ipv6(let v6):
      address = "\(v6)"
    case .name(let hostname, _):
      address = hostname
    @unknown default:
      return
    }
    // Drop an IPv6 zone index ("%en0"): a URI cannot carry it.
    let host = address.split(separator: "%", maxSplits: 1).first.map(String.init) ?? address
    sink?(["name": name, "host": host, "port": port, "txt": txt])
  }

  private func finish(_ connection: NWConnection) {
    connection.stateUpdateHandler = nil
    connection.cancel()
    resolvers.removeAll { $0 === connection }
  }

  private func fail(_ error: NWError) {
    let events = sink
    stop()
    let code = Self.isPolicyDenied(error) ? "PERMISSION_DENIED" : "DISCOVERY_FAILED"
    events?(FlutterError(code: code, message: "\(error)", details: nil))
    events?(FlutterEndOfEventStream)
  }

  private static func isPolicyDenied(_ error: NWError) -> Bool {
    if case .dns(let code) = error {
      return code == DNSServiceErrorType(kDNSServiceErr_PolicyDenied)
    }
    return false
  }

  private func stop() {
    browser?.stateUpdateHandler = nil
    browser?.browseResultsChangedHandler = nil
    browser?.cancel()
    browser = nil
    for connection in resolvers {
      connection.stateUpdateHandler = nil
      connection.cancel()
    }
    resolvers.removeAll()
    sink = nil
  }
}
