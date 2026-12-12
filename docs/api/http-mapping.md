# HTTP mapping

The public API is Connect unary over plain HTTPS: one `POST` per RPC, no
streaming. The same request and response messages are carried in the
versioned Nearby envelope on local transports (see
[reference](reference.md#dekki-nearby-v1) and
[`docs/nearby-envelope.md`](../nearby-envelope.md)).

## Endpoint

```
POST /dekki.card.v1.CardTableService/<Method>
```

`<Method>` is the RPC name, for example `CreateSession`,
`GetRuleCatalog`, `ApplyCommand`, `ReadEvents`. The base URL depends on
the environment:

| Environment | Base URL |
| --- | --- |
| Local server | `http://127.0.0.1:8080` (binds `0.0.0.0:${PORT:-8080}`; override with `DEKKI_INTEROP_ADDR`) |
| Staging | `staging.` subdomain of `dekki.games` (private alpha; see #53) |
| Production | `api.dekki.games` (not published yet) |
| Sandbox | `api.sandbox.dekki.games` (defined in code, not live; see [sandbox](sandbox.md)) |

Health probes need no authentication. `GET /health` is liveness and
answers `{"status": "ok"}`. `GET /readyz` is readiness: it answers 200
only once the store answers and the signing keys have loaded, and
503 otherwise. Point monitors at these two. The server also routes
`GET /healthz`, but Cloud Run's frontend reserves that path and
answers its own 404 before the request reaches the service, so
`/healthz` works only on the local server and the LAN host, never on
`api.dekki.games` or the other Cloud Run deployments.

## Headers

| Header | Required | Value |
| --- | --- | --- |
| `Content-Type` | Yes | `application/proto` or `application/json` |
| `Connect-Protocol-Version` | Yes | `1` |
| `Authorization` | Yes, except `GetRuleCatalog` | `Bearer <token>` (see [authentication](authentication.md)) |

A missing or wrong `Connect-Protocol-Version` is refused with
`400 invalid_argument` ("expected Connect protocol version 1"). An
unsupported `Content-Type` is refused with `415 invalid_argument`
("expected application/proto or application/json").

## Encodings

The request's `Content-Type` selects the encoding, and the response uses
the same encoding.

### Binary: `application/proto`

The request body is the protobuf binary encoding of the request message;
the response body is the binary encoding of the response message. The
response always uses the request's encoding: binary in, binary out; JSON
in, JSON out.

### ProtoJSON: `application/json`

The request body is ProtoJSON: field names in lowerCamelCase, enums by
name, and **64-bit integers as decimal strings**. Fields at their
default value — zero numbers, `false`, empty strings, empty lists —
are omitted from the JSON; a missing field means its default, not an
error. This matters for every chip and version field: `small_blind`, `big_blind`, `starting_stack`,
`state_version`, `event_cursor`, `authority_epoch`,
`expected_state_version`, `completed_at_unix_ms`, and the like are
strings in JSON (`"smallBlind": "1"`) and numbers on the wire. Clients
that parse them as JSON numbers will silently lose precision above
2^53 — the chip ceiling is 2^53 − 1, chosen to stay exact in JavaScript,
but only if the value is read as a string first.

The interop fixture makes this visible: `GetRuleCatalog` over JSON
returns `"smallBlind": "1", "bigBlind": "2"` as strings, and the
checked-in interop test asserts exactly that (see
[`clients/ts/src/interop.ts`](../../clients/ts/src/interop.ts)).

An undecodable body — invalid binary, or invalid JSON — is refused with
`400 invalid_argument` ("invalid binary request" / "invalid JSON
request"), with an `ErrorInfo` detail naming the method.

## Limits

| Limit | Value |
| --- | --- |
| Service request body | 64 KiB |
| Catalog request body | 1 KiB |
| `ReadEvents` `limit` | Default 100, clamped to 500 |
| List `page_size` | Default 50, clamped to 100 |

Bodies over the limit are refused by the HTTP layer before the RPC runs.

## CORS

Browser clients are allowed through CORS for one configured origin per
deployment. In `identity-platform` mode the origin is required
(`DEKKI_INTEROP_ORIGIN`, set per environment by Terraform — staging
`https://play.staging.dekki.games`, production
`https://play.dekki.games`); the server refuses to start without it,
and likewise without `DEKKI_IDENTITY_PLATFORM_PROJECT`, instead of
silently verifying tokens against a default project (see #290). In
`test` mode the origin defaults to `http://localhost:8081`. `POST` is
allowed with the `Authorization`, `Content-Type` and
`Connect-Protocol-Version` headers. The
`Access-Control-Allow-Origin` header echoes the configured origin only —
it is never `*`, and an unconfigured origin gets no allow header. The
interop test checks both the configured origin and an unconfigured one.

## Responses

A successful call answers `200` with the response message in the
request's encoding. A failed call answers with the HTTP status for its
Connect code and a JSON error envelope — even when the request was
binary. See [errors](errors.md).

## Local transports

Native clients on the same network may use the same HTTP mapping against
a LAN host, or carry the same request and response messages in the
Nearby envelope (`dekki.nearby.v1.Envelope`): a length-prefixed frame
whose chunks reassemble into one unary request or response, with a
`Hello` / `HelloAck` version handshake and `Ping` / `Pong` keepalives.
The envelope, cursors and receipt semantics are the same; only the
framing differs. See
[`docs/nearby-envelope.md`](../nearby-envelope.md).
