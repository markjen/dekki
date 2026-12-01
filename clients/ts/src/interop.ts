import assert from 'node:assert/strict';
import { create, fromBinary, fromJsonString, toBinary } from '@bufbuild/protobuf';
import { ErrorInfoSchema } from './gen/dekki/card/v1/common_pb';
import {
  GetRuleCatalogRequestSchema,
  GetRuleCatalogResponseSchema,
} from './gen/dekki/card/v1/table_pb';

const url = new URL(
  '/dekki.card.v1.CardTableService/GetRuleCatalog',
  process.env.DEKKI_INTEROP_URL ?? 'http://127.0.0.1:8080',
);
const origin = 'http://localhost:8081';

async function post(contentType: string, body: BodyInit) {
  return fetch(url, {
    method: 'POST',
    headers: { 'Content-Type': contentType, 'Connect-Protocol-Version': '1' },
    body,
  });
}

const binary = await post(
  'application/proto',
  new Uint8Array(toBinary(GetRuleCatalogRequestSchema, create(GetRuleCatalogRequestSchema))),
);
assert.equal(binary.status, 200);
assert.equal(binary.headers.get('content-type'), 'application/proto');
const decoded = fromBinary(
  GetRuleCatalogResponseSchema,
  new Uint8Array(await binary.arrayBuffer()),
);

const json = await post('application/json', '{}');
assert.equal(json.status, 200);
assert.match(json.headers.get('content-type') ?? '', /^application\/json/);
const body = await json.text();
assert.match(body, /"smallBlind"\s*:\s*"1"/);
assert.match(body, /"bigBlind"\s*:\s*"2"/);
assert.deepEqual(fromJsonString(GetRuleCatalogResponseSchema, body), decoded);
assert.equal(decoded.options[0]?.defaults?.rulesVersion, 'interop-v1');

const invalid = await post('application/json', '{');
assert.equal(invalid.status, 400);
const error = (await invalid.json()) as {
  code: string;
  details: { type: string; value: string }[];
};
assert.equal(error.code, 'invalid_argument');
assert.equal(error.details.length, 1);
assert.equal(error.details[0]?.type, 'dekki.card.v1.ErrorInfo');
const detail = fromBinary(ErrorInfoSchema, Buffer.from(error.details[0]?.value ?? '', 'base64'));
assert.equal(detail.domain, 'dekki.card.v1');
assert.equal(detail.metadata.method, 'GetRuleCatalog');

for (const value of [origin, 'http://unconfigured.example']) {
  const preflight = await fetch(url, {
    method: 'OPTIONS',
    headers: {
      Origin: value,
      'Access-Control-Request-Method': 'POST',
      'Access-Control-Request-Headers': 'content-type,connect-protocol-version',
    },
  });
  assert.ok(preflight.ok);
  assert.notEqual(preflight.headers.get('access-control-allow-origin'), '*');
  assert.equal(preflight.headers.get('access-control-allow-origin') === value, value === origin);
}

console.log('Connect binary, ProtoJSON, error response and CORS checks passed.');
