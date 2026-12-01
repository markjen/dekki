---
layout: base.njk
title: Local play — LAN and Nearby
permalink: /local-play/
---

# Local play — LAN and Nearby

Not every table needs the internet. A Dekki table can run entirely on a
host device in the room: one player's device is the table's host, and
everyone else connects to it over Wi-Fi (LAN) or Nearby.

## How it works

- **One host, one writer.** The host device is the table's sole
  authority for its lifetime. It keeps the table's durable record in
  SQLite on the device.
- **LAN:** players join over the same Wi-Fi network, or the host's
  hotspot. Tables are discovered automatically, and a QR code on the
  host carries the connection details as a fallback.
- **Nearby:** players connect over the platform Nearby transport
  (Bluetooth / Wi-Fi) when they are close together, with no network at
  all.
- **Switching transports:** you can move between LAN and Nearby
  mid-table without losing your seat, your cards or your place in the
  hand — the table identity stays the same.

## Pairing safely

Before any cards move, the joining device checks the host's key
fingerprint — from the QR code or a short verification code shown during
pairing. If the fingerprint doesn't match, or pairing fails, the
connection closes and you pair again. A discovery code on its own does
not prove who the host is, so always check the fingerprint.

## If the host goes away

Play pauses while the host is unreachable — the table freezes, it never
promotes a different host — and resumes from the committed state when
you reconnect to the same host. A reconnect never replays a move twice:
retrying a command returns the committed result.

## Privacy of local tables

Local tables store their state on the host device and do not send hands
or table metadata to Dekki's cloud servers unless you explicitly use a
cloud feature. See the [privacy policy](/privacy/) for the full picture.

## What local play doesn't do yet

- There is no automatic host election: if the host leaves for good, the
  table stays frozen until that host returns.
- History from a local table can't yet be attached to a cloud account.
