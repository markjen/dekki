//
//  Generated code. Do not modify.
//  source: dekki/nearby/v1/envelope.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:core' as $core;

import 'package:fixnum/fixnum.dart' as $fixnum;
import 'package:protobuf/protobuf.dart' as $pb;

import 'envelope.pbenum.dart';

export 'envelope.pbenum.dart';

enum Envelope_Body {
  hello,
  helloAck,
  chunk,
  ping,
  pong,
  connectionError,
  notSet
}

/// One payload inside the Nearby length-prefixed frame.
class Envelope extends $pb.GeneratedMessage {
  factory Envelope({
    Hello? hello,
    HelloAck? helloAck,
    Chunk? chunk,
    Ping? ping,
    Pong? pong,
    RpcError? connectionError,
  }) {
    final $result = create();
    if (hello != null) {
      $result.hello = hello;
    }
    if (helloAck != null) {
      $result.helloAck = helloAck;
    }
    if (chunk != null) {
      $result.chunk = chunk;
    }
    if (ping != null) {
      $result.ping = ping;
    }
    if (pong != null) {
      $result.pong = pong;
    }
    if (connectionError != null) {
      $result.connectionError = connectionError;
    }
    return $result;
  }
  Envelope._() : super();
  factory Envelope.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory Envelope.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static const $core.Map<$core.int, Envelope_Body> _Envelope_BodyByTag = {
    1: Envelope_Body.hello,
    2: Envelope_Body.helloAck,
    3: Envelope_Body.chunk,
    4: Envelope_Body.ping,
    5: Envelope_Body.pong,
    6: Envelope_Body.connectionError,
    0: Envelope_Body.notSet
  };
  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'Envelope',
      package:
          const $pb.PackageName(_omitMessageNames ? '' : 'dekki.nearby.v1'),
      createEmptyInstance: create)
    ..oo(0, [1, 2, 3, 4, 5, 6])
    ..aOM<Hello>(1, _omitFieldNames ? '' : 'hello', subBuilder: Hello.create)
    ..aOM<HelloAck>(2, _omitFieldNames ? '' : 'helloAck',
        subBuilder: HelloAck.create)
    ..aOM<Chunk>(3, _omitFieldNames ? '' : 'chunk', subBuilder: Chunk.create)
    ..aOM<Ping>(4, _omitFieldNames ? '' : 'ping', subBuilder: Ping.create)
    ..aOM<Pong>(5, _omitFieldNames ? '' : 'pong', subBuilder: Pong.create)
    ..aOM<RpcError>(6, _omitFieldNames ? '' : 'connectionError',
        subBuilder: RpcError.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  Envelope clone() => Envelope()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  Envelope copyWith(void Function(Envelope) updates) =>
      super.copyWith((message) => updates(message as Envelope)) as Envelope;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static Envelope create() => Envelope._();
  Envelope createEmptyInstance() => create();
  static $pb.PbList<Envelope> createRepeated() => $pb.PbList<Envelope>();
  @$core.pragma('dart2js:noInline')
  static Envelope getDefault() =>
      _defaultInstance ??= $pb.GeneratedMessage.$_defaultFor<Envelope>(create);
  static Envelope? _defaultInstance;

  Envelope_Body whichBody() => _Envelope_BodyByTag[$_whichOneof(0)]!;
  void clearBody() => clearField($_whichOneof(0));

  /// Client hello, opening the connection.
  @$pb.TagNumber(1)
  Hello get hello => $_getN(0);
  @$pb.TagNumber(1)
  set hello(Hello v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasHello() => $_has(0);
  @$pb.TagNumber(1)
  void clearHello() => clearField(1);
  @$pb.TagNumber(1)
  Hello ensureHello() => $_ensure(0);

  /// Host hello acknowledgement, before any application frames.
  @$pb.TagNumber(2)
  HelloAck get helloAck => $_getN(1);
  @$pb.TagNumber(2)
  set helloAck(HelloAck v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasHelloAck() => $_has(1);
  @$pb.TagNumber(2)
  void clearHelloAck() => clearField(2);
  @$pb.TagNumber(2)
  HelloAck ensureHelloAck() => $_ensure(1);

  /// One chunk of a unary application message.
  @$pb.TagNumber(3)
  Chunk get chunk => $_getN(2);
  @$pb.TagNumber(3)
  set chunk(Chunk v) {
    setField(3, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasChunk() => $_has(2);
  @$pb.TagNumber(3)
  void clearChunk() => clearField(3);
  @$pb.TagNumber(3)
  Chunk ensureChunk() => $_ensure(2);

  /// Keepalive request.
  @$pb.TagNumber(4)
  Ping get ping => $_getN(3);
  @$pb.TagNumber(4)
  set ping(Ping v) {
    setField(4, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasPing() => $_has(3);
  @$pb.TagNumber(4)
  void clearPing() => clearField(4);
  @$pb.TagNumber(4)
  Ping ensurePing() => $_ensure(3);

  /// Keepalive reply.
  @$pb.TagNumber(5)
  Pong get pong => $_getN(4);
  @$pb.TagNumber(5)
  set pong(Pong v) {
    setField(5, v);
  }

  @$pb.TagNumber(5)
  $core.bool hasPong() => $_has(4);
  @$pb.TagNumber(5)
  void clearPong() => clearField(5);
  @$pb.TagNumber(5)
  Pong ensurePong() => $_ensure(4);

  /// An envelope-level error; it has no correlation ID.
  @$pb.TagNumber(6)
  RpcError get connectionError => $_getN(5);
  @$pb.TagNumber(6)
  set connectionError(RpcError v) {
    setField(6, v);
  }

  @$pb.TagNumber(6)
  $core.bool hasConnectionError() => $_has(5);
  @$pb.TagNumber(6)
  void clearConnectionError() => clearField(6);
  @$pb.TagNumber(6)
  RpcError ensureConnectionError() => $_ensure(5);
}

/// Sent by the client after the transport authenticates the host.
class Hello extends $pb.GeneratedMessage {
  factory Hello({
    $core.Iterable<$core.int>? versions,
  }) {
    final $result = create();
    if (versions != null) {
      $result.versions.addAll(versions);
    }
    return $result;
  }
  Hello._() : super();
  factory Hello.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory Hello.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'Hello',
      package:
          const $pb.PackageName(_omitMessageNames ? '' : 'dekki.nearby.v1'),
      createEmptyInstance: create)
    ..p<$core.int>(1, _omitFieldNames ? '' : 'versions', $pb.PbFieldType.KU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  Hello clone() => Hello()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  Hello copyWith(void Function(Hello) updates) =>
      super.copyWith((message) => updates(message as Hello)) as Hello;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static Hello create() => Hello._();
  Hello createEmptyInstance() => create();
  static $pb.PbList<Hello> createRepeated() => $pb.PbList<Hello>();
  @$core.pragma('dart2js:noInline')
  static Hello getDefault() =>
      _defaultInstance ??= $pb.GeneratedMessage.$_defaultFor<Hello>(create);
  static Hello? _defaultInstance;

  /// Supported nonzero envelope versions.
  @$pb.TagNumber(1)
  $core.List<$core.int> get versions => $_getList(0);
}

/// Sent by the host before accepting any application frames.
class HelloAck extends $pb.GeneratedMessage {
  factory HelloAck({
    $core.int? version,
  }) {
    final $result = create();
    if (version != null) {
      $result.version = version;
    }
    return $result;
  }
  HelloAck._() : super();
  factory HelloAck.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory HelloAck.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'HelloAck',
      package:
          const $pb.PackageName(_omitMessageNames ? '' : 'dekki.nearby.v1'),
      createEmptyInstance: create)
    ..a<$core.int>(1, _omitFieldNames ? '' : 'version', $pb.PbFieldType.OU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  HelloAck clone() => HelloAck()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  HelloAck copyWith(void Function(HelloAck) updates) =>
      super.copyWith((message) => updates(message as HelloAck)) as HelloAck;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static HelloAck create() => HelloAck._();
  HelloAck createEmptyInstance() => create();
  static $pb.PbList<HelloAck> createRepeated() => $pb.PbList<HelloAck>();
  @$core.pragma('dart2js:noInline')
  static HelloAck getDefault() =>
      _defaultInstance ??= $pb.GeneratedMessage.$_defaultFor<HelloAck>(create);
  static HelloAck? _defaultInstance;

  /// Highest mutually supported nonzero version.
  @$pb.TagNumber(1)
  $core.int get version => $_getIZ(0);
  @$pb.TagNumber(1)
  set version($core.int v) {
    $_setUnsignedInt32(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasVersion() => $_has(0);
  @$pb.TagNumber(1)
  void clearVersion() => clearField(1);
}

/// Consecutive chunks with the same nonzero correlation ID and kind form a message.
class Chunk extends $pb.GeneratedMessage {
  factory Chunk({
    $fixnum.Int64? correlationId,
    ChunkKind? kind,
    $core.int? index,
    $core.bool? finalChunk,
    $core.String? method,
    $core.List<$core.int>? payload,
  }) {
    final $result = create();
    if (correlationId != null) {
      $result.correlationId = correlationId;
    }
    if (kind != null) {
      $result.kind = kind;
    }
    if (index != null) {
      $result.index = index;
    }
    if (finalChunk != null) {
      $result.finalChunk = finalChunk;
    }
    if (method != null) {
      $result.method = method;
    }
    if (payload != null) {
      $result.payload = payload;
    }
    return $result;
  }
  Chunk._() : super();
  factory Chunk.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory Chunk.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'Chunk',
      package:
          const $pb.PackageName(_omitMessageNames ? '' : 'dekki.nearby.v1'),
      createEmptyInstance: create)
    ..a<$fixnum.Int64>(
        1, _omitFieldNames ? '' : 'correlationId', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..e<ChunkKind>(2, _omitFieldNames ? '' : 'kind', $pb.PbFieldType.OE,
        defaultOrMaker: ChunkKind.CHUNK_KIND_UNSPECIFIED,
        valueOf: ChunkKind.valueOf,
        enumValues: ChunkKind.values)
    ..a<$core.int>(3, _omitFieldNames ? '' : 'index', $pb.PbFieldType.OU3)
    ..aOB(4, _omitFieldNames ? '' : 'finalChunk')
    ..aOS(5, _omitFieldNames ? '' : 'method')
    ..a<$core.List<$core.int>>(
        6, _omitFieldNames ? '' : 'payload', $pb.PbFieldType.OY)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  Chunk clone() => Chunk()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  Chunk copyWith(void Function(Chunk) updates) =>
      super.copyWith((message) => updates(message as Chunk)) as Chunk;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static Chunk create() => Chunk._();
  Chunk createEmptyInstance() => create();
  static $pb.PbList<Chunk> createRepeated() => $pb.PbList<Chunk>();
  @$core.pragma('dart2js:noInline')
  static Chunk getDefault() =>
      _defaultInstance ??= $pb.GeneratedMessage.$_defaultFor<Chunk>(create);
  static Chunk? _defaultInstance;

  /// Nonzero ID shared by every chunk of one message.
  @$pb.TagNumber(1)
  $fixnum.Int64 get correlationId => $_getI64(0);
  @$pb.TagNumber(1)
  set correlationId($fixnum.Int64 v) {
    $_setInt64(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasCorrelationId() => $_has(0);
  @$pb.TagNumber(1)
  void clearCorrelationId() => clearField(1);

  /// Which message this chunk belongs to.
  @$pb.TagNumber(2)
  ChunkKind get kind => $_getN(1);
  @$pb.TagNumber(2)
  set kind(ChunkKind v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasKind() => $_has(1);
  @$pb.TagNumber(2)
  void clearKind() => clearField(2);

  /// The chunk's position within the message, starting at 0.
  @$pb.TagNumber(3)
  $core.int get index => $_getIZ(2);
  @$pb.TagNumber(3)
  set index($core.int v) {
    $_setUnsignedInt32(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasIndex() => $_has(2);
  @$pb.TagNumber(3)
  void clearIndex() => clearField(3);

  /// True on the last chunk of the message.
  @$pb.TagNumber(4)
  $core.bool get finalChunk => $_getBF(3);
  @$pb.TagNumber(4)
  set finalChunk($core.bool v) {
    $_setBool(3, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasFinalChunk() => $_has(3);
  @$pb.TagNumber(4)
  void clearFinalChunk() => clearField(4);

  /// CardTableService method name. Present only in the first request chunk.
  @$pb.TagNumber(5)
  $core.String get method => $_getSZ(4);
  @$pb.TagNumber(5)
  set method($core.String v) {
    $_setString(4, v);
  }

  @$pb.TagNumber(5)
  $core.bool hasMethod() => $_has(4);
  @$pb.TagNumber(5)
  void clearMethod() => clearField(5);

  /// Binary RPC payload, or a serialized RpcError for CHUNK_KIND_ERROR.
  @$pb.TagNumber(6)
  $core.List<$core.int> get payload => $_getN(5);
  @$pb.TagNumber(6)
  set payload($core.List<$core.int> v) {
    $_setBytes(5, v);
  }

  @$pb.TagNumber(6)
  $core.bool hasPayload() => $_has(5);
  @$pb.TagNumber(6)
  void clearPayload() => clearField(6);
}

/// Canonical service error information. An envelope-level error has no correlation ID.
class RpcError extends $pb.GeneratedMessage {
  factory RpcError({
    $core.int? code,
    $core.List<$core.int>? errorInfo,
  }) {
    final $result = create();
    if (code != null) {
      $result.code = code;
    }
    if (errorInfo != null) {
      $result.errorInfo = errorInfo;
    }
    return $result;
  }
  RpcError._() : super();
  factory RpcError.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory RpcError.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'RpcError',
      package:
          const $pb.PackageName(_omitMessageNames ? '' : 'dekki.nearby.v1'),
      createEmptyInstance: create)
    ..a<$core.int>(1, _omitFieldNames ? '' : 'code', $pb.PbFieldType.OU3)
    ..a<$core.List<$core.int>>(
        2, _omitFieldNames ? '' : 'errorInfo', $pb.PbFieldType.OY)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  RpcError clone() => RpcError()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  RpcError copyWith(void Function(RpcError) updates) =>
      super.copyWith((message) => updates(message as RpcError)) as RpcError;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static RpcError create() => RpcError._();
  RpcError createEmptyInstance() => create();
  static $pb.PbList<RpcError> createRepeated() => $pb.PbList<RpcError>();
  @$core.pragma('dart2js:noInline')
  static RpcError getDefault() =>
      _defaultInstance ??= $pb.GeneratedMessage.$_defaultFor<RpcError>(create);
  static RpcError? _defaultInstance;

  /// Canonical gRPC status number. OK (0) is not an error.
  @$pb.TagNumber(1)
  $core.int get code => $_getIZ(0);
  @$pb.TagNumber(1)
  set code($core.int v) {
    $_setUnsignedInt32(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasCode() => $_has(0);
  @$pb.TagNumber(1)
  void clearCode() => clearField(1);

  /// Optional serialized dekki.card.v1.ErrorInfo.
  @$pb.TagNumber(2)
  $core.List<$core.int> get errorInfo => $_getN(1);
  @$pb.TagNumber(2)
  set errorInfo($core.List<$core.int> v) {
    $_setBytes(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasErrorInfo() => $_has(1);
  @$pb.TagNumber(2)
  void clearErrorInfo() => clearField(2);
}

/// Keepalive request with a sender-selected nonzero nonce.
class Ping extends $pb.GeneratedMessage {
  factory Ping({
    $fixnum.Int64? nonce,
  }) {
    final $result = create();
    if (nonce != null) {
      $result.nonce = nonce;
    }
    return $result;
  }
  Ping._() : super();
  factory Ping.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory Ping.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'Ping',
      package:
          const $pb.PackageName(_omitMessageNames ? '' : 'dekki.nearby.v1'),
      createEmptyInstance: create)
    ..a<$fixnum.Int64>(1, _omitFieldNames ? '' : 'nonce', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  Ping clone() => Ping()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  Ping copyWith(void Function(Ping) updates) =>
      super.copyWith((message) => updates(message as Ping)) as Ping;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static Ping create() => Ping._();
  Ping createEmptyInstance() => create();
  static $pb.PbList<Ping> createRepeated() => $pb.PbList<Ping>();
  @$core.pragma('dart2js:noInline')
  static Ping getDefault() =>
      _defaultInstance ??= $pb.GeneratedMessage.$_defaultFor<Ping>(create);
  static Ping? _defaultInstance;

  /// Nonzero nonce, echoed back in the Pong.
  @$pb.TagNumber(1)
  $fixnum.Int64 get nonce => $_getI64(0);
  @$pb.TagNumber(1)
  set nonce($fixnum.Int64 v) {
    $_setInt64(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasNonce() => $_has(0);
  @$pb.TagNumber(1)
  void clearNonce() => clearField(1);
}

/// Keepalive reply echoing the request nonce.
class Pong extends $pb.GeneratedMessage {
  factory Pong({
    $fixnum.Int64? nonce,
  }) {
    final $result = create();
    if (nonce != null) {
      $result.nonce = nonce;
    }
    return $result;
  }
  Pong._() : super();
  factory Pong.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory Pong.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'Pong',
      package:
          const $pb.PackageName(_omitMessageNames ? '' : 'dekki.nearby.v1'),
      createEmptyInstance: create)
    ..a<$fixnum.Int64>(1, _omitFieldNames ? '' : 'nonce', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  Pong clone() => Pong()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  Pong copyWith(void Function(Pong) updates) =>
      super.copyWith((message) => updates(message as Pong)) as Pong;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static Pong create() => Pong._();
  Pong createEmptyInstance() => create();
  static $pb.PbList<Pong> createRepeated() => $pb.PbList<Pong>();
  @$core.pragma('dart2js:noInline')
  static Pong getDefault() =>
      _defaultInstance ??= $pb.GeneratedMessage.$_defaultFor<Pong>(create);
  static Pong? _defaultInstance;

  /// The nonce from the Ping being answered.
  @$pb.TagNumber(1)
  $fixnum.Int64 get nonce => $_getI64(0);
  @$pb.TagNumber(1)
  set nonce($fixnum.Int64 v) {
    $_setInt64(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasNonce() => $_has(0);
  @$pb.TagNumber(1)
  void clearNonce() => clearField(1);
}

const _omitFieldNames = $core.bool.fromEnvironment('protobuf.omit_field_names');
const _omitMessageNames =
    $core.bool.fromEnvironment('protobuf.omit_message_names');
