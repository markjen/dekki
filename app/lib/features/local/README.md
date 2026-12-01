Local LAN host pairing and Nearby play UI (owned by #111).

Pairing protocol implementation lives in `pairing/` (#103): the QR
payload, the short authentication string, the pinned-TLS client
(`lib/api/local_tls.dart`) and the pairing service with secure
credential storage. The screens that drive it are #111.
