//
//  Generated code. Do not modify.
//  source: dekki/card/v1/account.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:convert' as $convert;
import 'dart:core' as $core;
import 'dart:typed_data' as $typed_data;

@$core.Deprecated('Use accountDeletionPhaseDescriptor instead')
const AccountDeletionPhase$json = {
  '1': 'AccountDeletionPhase',
  '2': [
    {'1': 'ACCOUNT_DELETION_PHASE_UNSPECIFIED', '2': 0},
    {'1': 'ACCOUNT_DELETION_PHASE_PENDING', '2': 1},
    {'1': 'ACCOUNT_DELETION_PHASE_RETIRED', '2': 2},
    {'1': 'ACCOUNT_DELETION_PHASE_COMPLETE', '2': 3},
  ],
};

/// Descriptor for `AccountDeletionPhase`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List accountDeletionPhaseDescriptor = $convert.base64Decode(
    'ChRBY2NvdW50RGVsZXRpb25QaGFzZRImCiJBQ0NPVU5UX0RFTEVUSU9OX1BIQVNFX1VOU1BFQ0'
    'lGSUVEEAASIgoeQUNDT1VOVF9ERUxFVElPTl9QSEFTRV9QRU5ESU5HEAESIgoeQUNDT1VOVF9E'
    'RUxFVElPTl9QSEFTRV9SRVRJUkVEEAISIwofQUNDT1VOVF9ERUxFVElPTl9QSEFTRV9DT01QTE'
    'VURRAD');

@$core.Deprecated('Use accountLinkPhaseDescriptor instead')
const AccountLinkPhase$json = {
  '1': 'AccountLinkPhase',
  '2': [
    {'1': 'ACCOUNT_LINK_PHASE_UNSPECIFIED', '2': 0},
    {'1': 'ACCOUNT_LINK_PHASE_PENDING', '2': 1},
    {'1': 'ACCOUNT_LINK_PHASE_NEEDS_RESOLUTION', '2': 2},
    {'1': 'ACCOUNT_LINK_PHASE_COMPLETE', '2': 3},
  ],
};

/// Descriptor for `AccountLinkPhase`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List accountLinkPhaseDescriptor = $convert.base64Decode(
    'ChBBY2NvdW50TGlua1BoYXNlEiIKHkFDQ09VTlRfTElOS19QSEFTRV9VTlNQRUNJRklFRBAAEh'
    '4KGkFDQ09VTlRfTElOS19QSEFTRV9QRU5ESU5HEAESJwojQUNDT1VOVF9MSU5LX1BIQVNFX05F'
    'RURTX1JFU09MVVRJT04QAhIfChtBQ0NPVU5UX0xJTktfUEhBU0VfQ09NUExFVEUQAw==');

@$core.Deprecated('Use keepAccountLinkMembershipDescriptor instead')
const KeepAccountLinkMembership$json = {
  '1': 'KeepAccountLinkMembership',
  '2': [
    {'1': 'KEEP_ACCOUNT_LINK_MEMBERSHIP_UNSPECIFIED', '2': 0},
    {'1': 'KEEP_ACCOUNT_LINK_MEMBERSHIP_GUEST', '2': 1},
    {'1': 'KEEP_ACCOUNT_LINK_MEMBERSHIP_ACCOUNT', '2': 2},
  ],
};

/// Descriptor for `KeepAccountLinkMembership`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List keepAccountLinkMembershipDescriptor = $convert.base64Decode(
    'ChlLZWVwQWNjb3VudExpbmtNZW1iZXJzaGlwEiwKKEtFRVBfQUNDT1VOVF9MSU5LX01FTUJFUl'
    'NISVBfVU5TUEVDSUZJRUQQABImCiJLRUVQX0FDQ09VTlRfTElOS19NRU1CRVJTSElQX0dVRVNU'
    'EAESKAokS0VFUF9BQ0NPVU5UX0xJTktfTUVNQkVSU0hJUF9BQ0NPVU5UEAI=');

@$core.Deprecated('Use deleteAccountRequestDescriptor instead')
const DeleteAccountRequest$json = {
  '1': 'DeleteAccountRequest',
  '2': [
    {'1': 'request_id', '3': 1, '4': 1, '5': 9, '10': 'requestId'},
  ],
};

/// Descriptor for `DeleteAccountRequest`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List deleteAccountRequestDescriptor = $convert.base64Decode(
    'ChREZWxldGVBY2NvdW50UmVxdWVzdBIdCgpyZXF1ZXN0X2lkGAEgASgJUglyZXF1ZXN0SWQ=');

@$core.Deprecated('Use deleteAccountResponseDescriptor instead')
const DeleteAccountResponse$json = {
  '1': 'DeleteAccountResponse',
  '2': [
    {
      '1': 'status',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.AccountDeletionStatus',
      '10': 'status'
    },
  ],
};

/// Descriptor for `DeleteAccountResponse`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List deleteAccountResponseDescriptor = $convert.base64Decode(
    'ChVEZWxldGVBY2NvdW50UmVzcG9uc2USPAoGc3RhdHVzGAEgASgLMiQuZGVra2kuY2FyZC52MS'
    '5BY2NvdW50RGVsZXRpb25TdGF0dXNSBnN0YXR1cw==');

@$core.Deprecated('Use getAccountDeletionStatusRequestDescriptor instead')
const GetAccountDeletionStatusRequest$json = {
  '1': 'GetAccountDeletionStatusRequest',
};

/// Descriptor for `GetAccountDeletionStatusRequest`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List getAccountDeletionStatusRequestDescriptor =
    $convert.base64Decode('Ch9HZXRBY2NvdW50RGVsZXRpb25TdGF0dXNSZXF1ZXN0');

@$core.Deprecated('Use getAccountDeletionStatusResponseDescriptor instead')
const GetAccountDeletionStatusResponse$json = {
  '1': 'GetAccountDeletionStatusResponse',
  '2': [
    {
      '1': 'status',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.AccountDeletionStatus',
      '10': 'status'
    },
  ],
};

/// Descriptor for `GetAccountDeletionStatusResponse`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List getAccountDeletionStatusResponseDescriptor =
    $convert.base64Decode(
        'CiBHZXRBY2NvdW50RGVsZXRpb25TdGF0dXNSZXNwb25zZRI8CgZzdGF0dXMYASABKAsyJC5kZW'
        'traS5jYXJkLnYxLkFjY291bnREZWxldGlvblN0YXR1c1IGc3RhdHVz');

@$core.Deprecated('Use accountDeletionStatusDescriptor instead')
const AccountDeletionStatus$json = {
  '1': 'AccountDeletionStatus',
  '2': [
    {'1': 'request_id', '3': 1, '4': 1, '5': 9, '10': 'requestId'},
    {
      '1': 'phase',
      '3': 2,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.AccountDeletionPhase',
      '10': 'phase'
    },
    {'1': 'retired_tables', '3': 3, '4': 1, '5': 13, '10': 'retiredTables'},
    {'1': 'pending_tables', '3': 4, '4': 1, '5': 13, '10': 'pendingTables'},
  ],
};

/// Descriptor for `AccountDeletionStatus`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List accountDeletionStatusDescriptor = $convert.base64Decode(
    'ChVBY2NvdW50RGVsZXRpb25TdGF0dXMSHQoKcmVxdWVzdF9pZBgBIAEoCVIJcmVxdWVzdElkEj'
    'kKBXBoYXNlGAIgASgOMiMuZGVra2kuY2FyZC52MS5BY2NvdW50RGVsZXRpb25QaGFzZVIFcGhh'
    'c2USJQoOcmV0aXJlZF90YWJsZXMYAyABKA1SDXJldGlyZWRUYWJsZXMSJQoOcGVuZGluZ190YW'
    'JsZXMYBCABKA1SDXBlbmRpbmdUYWJsZXM=');

@$core.Deprecated('Use beginAccountLinkRequestDescriptor instead')
const BeginAccountLinkRequest$json = {
  '1': 'BeginAccountLinkRequest',
  '2': [
    {'1': 'request_id', '3': 1, '4': 1, '5': 9, '10': 'requestId'},
    {
      '1': 'target_identity_token',
      '3': 2,
      '4': 1,
      '5': 9,
      '10': 'targetIdentityToken'
    },
  ],
};

/// Descriptor for `BeginAccountLinkRequest`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List beginAccountLinkRequestDescriptor = $convert.base64Decode(
    'ChdCZWdpbkFjY291bnRMaW5rUmVxdWVzdBIdCgpyZXF1ZXN0X2lkGAEgASgJUglyZXF1ZXN0SW'
    'QSMgoVdGFyZ2V0X2lkZW50aXR5X3Rva2VuGAIgASgJUhN0YXJnZXRJZGVudGl0eVRva2Vu');

@$core.Deprecated('Use beginAccountLinkResponseDescriptor instead')
const BeginAccountLinkResponse$json = {
  '1': 'BeginAccountLinkResponse',
  '2': [
    {
      '1': 'status',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.AccountLinkStatus',
      '10': 'status'
    },
  ],
};

/// Descriptor for `BeginAccountLinkResponse`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List beginAccountLinkResponseDescriptor =
    $convert.base64Decode(
        'ChhCZWdpbkFjY291bnRMaW5rUmVzcG9uc2USOAoGc3RhdHVzGAEgASgLMiAuZGVra2kuY2FyZC'
        '52MS5BY2NvdW50TGlua1N0YXR1c1IGc3RhdHVz');

@$core.Deprecated('Use resolveAccountLinkConflictRequestDescriptor instead')
const ResolveAccountLinkConflictRequest$json = {
  '1': 'ResolveAccountLinkConflictRequest',
  '2': [
    {'1': 'link_id', '3': 1, '4': 1, '5': 9, '10': 'linkId'},
    {'1': 'request_id', '3': 2, '4': 1, '5': 9, '10': 'requestId'},
    {'1': 'session_id', '3': 3, '4': 1, '5': 9, '10': 'sessionId'},
    {
      '1': 'expected_guest_member_id',
      '3': 4,
      '4': 1,
      '5': 9,
      '10': 'expectedGuestMemberId'
    },
    {
      '1': 'expected_account_member_id',
      '3': 5,
      '4': 1,
      '5': 9,
      '10': 'expectedAccountMemberId'
    },
    {
      '1': 'keep',
      '3': 6,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.KeepAccountLinkMembership',
      '10': 'keep'
    },
  ],
};

/// Descriptor for `ResolveAccountLinkConflictRequest`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List resolveAccountLinkConflictRequestDescriptor = $convert.base64Decode(
    'CiFSZXNvbHZlQWNjb3VudExpbmtDb25mbGljdFJlcXVlc3QSFwoHbGlua19pZBgBIAEoCVIGbG'
    'lua0lkEh0KCnJlcXVlc3RfaWQYAiABKAlSCXJlcXVlc3RJZBIdCgpzZXNzaW9uX2lkGAMgASgJ'
    'UglzZXNzaW9uSWQSNwoYZXhwZWN0ZWRfZ3Vlc3RfbWVtYmVyX2lkGAQgASgJUhVleHBlY3RlZE'
    'd1ZXN0TWVtYmVySWQSOwoaZXhwZWN0ZWRfYWNjb3VudF9tZW1iZXJfaWQYBSABKAlSF2V4cGVj'
    'dGVkQWNjb3VudE1lbWJlcklkEjwKBGtlZXAYBiABKA4yKC5kZWtraS5jYXJkLnYxLktlZXBBY2'
    'NvdW50TGlua01lbWJlcnNoaXBSBGtlZXA=');

@$core.Deprecated('Use resolveAccountLinkConflictResponseDescriptor instead')
const ResolveAccountLinkConflictResponse$json = {
  '1': 'ResolveAccountLinkConflictResponse',
  '2': [
    {
      '1': 'status',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.AccountLinkStatus',
      '10': 'status'
    },
  ],
};

/// Descriptor for `ResolveAccountLinkConflictResponse`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List resolveAccountLinkConflictResponseDescriptor =
    $convert.base64Decode(
        'CiJSZXNvbHZlQWNjb3VudExpbmtDb25mbGljdFJlc3BvbnNlEjgKBnN0YXR1cxgBIAEoCzIgLm'
        'Rla2tpLmNhcmQudjEuQWNjb3VudExpbmtTdGF0dXNSBnN0YXR1cw==');

@$core.Deprecated('Use getAccountLinkStatusRequestDescriptor instead')
const GetAccountLinkStatusRequest$json = {
  '1': 'GetAccountLinkStatusRequest',
  '2': [
    {'1': 'link_id', '3': 1, '4': 1, '5': 9, '10': 'linkId'},
  ],
};

/// Descriptor for `GetAccountLinkStatusRequest`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List getAccountLinkStatusRequestDescriptor =
    $convert.base64Decode(
        'ChtHZXRBY2NvdW50TGlua1N0YXR1c1JlcXVlc3QSFwoHbGlua19pZBgBIAEoCVIGbGlua0lk');

@$core.Deprecated('Use getAccountLinkStatusResponseDescriptor instead')
const GetAccountLinkStatusResponse$json = {
  '1': 'GetAccountLinkStatusResponse',
  '2': [
    {
      '1': 'status',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.AccountLinkStatus',
      '10': 'status'
    },
  ],
};

/// Descriptor for `GetAccountLinkStatusResponse`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List getAccountLinkStatusResponseDescriptor =
    $convert.base64Decode(
        'ChxHZXRBY2NvdW50TGlua1N0YXR1c1Jlc3BvbnNlEjgKBnN0YXR1cxgBIAEoCzIgLmRla2tpLm'
        'NhcmQudjEuQWNjb3VudExpbmtTdGF0dXNSBnN0YXR1cw==');

@$core.Deprecated('Use accountLinkStatusDescriptor instead')
const AccountLinkStatus$json = {
  '1': 'AccountLinkStatus',
  '2': [
    {'1': 'link_id', '3': 1, '4': 1, '5': 9, '10': 'linkId'},
    {
      '1': 'phase',
      '3': 2,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.AccountLinkPhase',
      '10': 'phase'
    },
    {
      '1': 'conflicts',
      '3': 3,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.AccountLinkConflict',
      '10': 'conflicts'
    },
  ],
};

/// Descriptor for `AccountLinkStatus`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List accountLinkStatusDescriptor = $convert.base64Decode(
    'ChFBY2NvdW50TGlua1N0YXR1cxIXCgdsaW5rX2lkGAEgASgJUgZsaW5rSWQSNQoFcGhhc2UYAi'
    'ABKA4yHy5kZWtraS5jYXJkLnYxLkFjY291bnRMaW5rUGhhc2VSBXBoYXNlEkAKCWNvbmZsaWN0'
    'cxgDIAMoCzIiLmRla2tpLmNhcmQudjEuQWNjb3VudExpbmtDb25mbGljdFIJY29uZmxpY3Rz');

@$core.Deprecated('Use accountLinkConflictDescriptor instead')
const AccountLinkConflict$json = {
  '1': 'AccountLinkConflict',
  '2': [
    {'1': 'session_id', '3': 1, '4': 1, '5': 9, '10': 'sessionId'},
    {'1': 'guest_member_id', '3': 2, '4': 1, '5': 9, '10': 'guestMemberId'},
    {'1': 'account_member_id', '3': 3, '4': 1, '5': 9, '10': 'accountMemberId'},
    {'1': 'can_resolve', '3': 4, '4': 1, '5': 8, '10': 'canResolve'},
    {
      '1': 'required_choice',
      '3': 5,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.KeepAccountLinkMembership',
      '9': 0,
      '10': 'requiredChoice',
      '17': true
    },
  ],
  '8': [
    {'1': '_required_choice'},
  ],
};

/// Descriptor for `AccountLinkConflict`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List accountLinkConflictDescriptor = $convert.base64Decode(
    'ChNBY2NvdW50TGlua0NvbmZsaWN0Eh0KCnNlc3Npb25faWQYASABKAlSCXNlc3Npb25JZBImCg'
    '9ndWVzdF9tZW1iZXJfaWQYAiABKAlSDWd1ZXN0TWVtYmVySWQSKgoRYWNjb3VudF9tZW1iZXJf'
    'aWQYAyABKAlSD2FjY291bnRNZW1iZXJJZBIfCgtjYW5fcmVzb2x2ZRgEIAEoCFIKY2FuUmVzb2'
    'x2ZRJWCg9yZXF1aXJlZF9jaG9pY2UYBSABKA4yKC5kZWtraS5jYXJkLnYxLktlZXBBY2NvdW50'
    'TGlua01lbWJlcnNoaXBIAFIOcmVxdWlyZWRDaG9pY2WIAQFCEgoQX3JlcXVpcmVkX2Nob2ljZQ'
    '==');

const $core.Map<$core.String, $core.dynamic> AccountLinkServiceBase$json = {
  '1': 'AccountLinkService',
  '2': [
    {
      '1': 'BeginAccountLink',
      '2': '.dekki.card.v1.BeginAccountLinkRequest',
      '3': '.dekki.card.v1.BeginAccountLinkResponse'
    },
    {
      '1': 'ResolveAccountLinkConflict',
      '2': '.dekki.card.v1.ResolveAccountLinkConflictRequest',
      '3': '.dekki.card.v1.ResolveAccountLinkConflictResponse'
    },
    {
      '1': 'GetAccountLinkStatus',
      '2': '.dekki.card.v1.GetAccountLinkStatusRequest',
      '3': '.dekki.card.v1.GetAccountLinkStatusResponse'
    },
  ],
};

@$core.Deprecated('Use accountLinkServiceDescriptor instead')
const $core.Map<$core.String, $core.Map<$core.String, $core.dynamic>>
    AccountLinkServiceBase$messageJson = {
  '.dekki.card.v1.BeginAccountLinkRequest': BeginAccountLinkRequest$json,
  '.dekki.card.v1.BeginAccountLinkResponse': BeginAccountLinkResponse$json,
  '.dekki.card.v1.AccountLinkStatus': AccountLinkStatus$json,
  '.dekki.card.v1.AccountLinkConflict': AccountLinkConflict$json,
  '.dekki.card.v1.ResolveAccountLinkConflictRequest':
      ResolveAccountLinkConflictRequest$json,
  '.dekki.card.v1.ResolveAccountLinkConflictResponse':
      ResolveAccountLinkConflictResponse$json,
  '.dekki.card.v1.GetAccountLinkStatusRequest':
      GetAccountLinkStatusRequest$json,
  '.dekki.card.v1.GetAccountLinkStatusResponse':
      GetAccountLinkStatusResponse$json,
};

/// Descriptor for `AccountLinkService`. Decode as a `google.protobuf.ServiceDescriptorProto`.
final $typed_data.Uint8List accountLinkServiceDescriptor = $convert.base64Decode(
    'ChJBY2NvdW50TGlua1NlcnZpY2USYwoQQmVnaW5BY2NvdW50TGluaxImLmRla2tpLmNhcmQudj'
    'EuQmVnaW5BY2NvdW50TGlua1JlcXVlc3QaJy5kZWtraS5jYXJkLnYxLkJlZ2luQWNjb3VudExp'
    'bmtSZXNwb25zZRKBAQoaUmVzb2x2ZUFjY291bnRMaW5rQ29uZmxpY3QSMC5kZWtraS5jYXJkLn'
    'YxLlJlc29sdmVBY2NvdW50TGlua0NvbmZsaWN0UmVxdWVzdBoxLmRla2tpLmNhcmQudjEuUmVz'
    'b2x2ZUFjY291bnRMaW5rQ29uZmxpY3RSZXNwb25zZRJvChRHZXRBY2NvdW50TGlua1N0YXR1cx'
    'IqLmRla2tpLmNhcmQudjEuR2V0QWNjb3VudExpbmtTdGF0dXNSZXF1ZXN0GisuZGVra2kuY2Fy'
    'ZC52MS5HZXRBY2NvdW50TGlua1N0YXR1c1Jlc3BvbnNl');

const $core.Map<$core.String, $core.dynamic> AccountDeletionServiceBase$json = {
  '1': 'AccountDeletionService',
  '2': [
    {
      '1': 'DeleteAccount',
      '2': '.dekki.card.v1.DeleteAccountRequest',
      '3': '.dekki.card.v1.DeleteAccountResponse'
    },
    {
      '1': 'GetAccountDeletionStatus',
      '2': '.dekki.card.v1.GetAccountDeletionStatusRequest',
      '3': '.dekki.card.v1.GetAccountDeletionStatusResponse'
    },
  ],
};

@$core.Deprecated('Use accountDeletionServiceDescriptor instead')
const $core.Map<$core.String, $core.Map<$core.String, $core.dynamic>>
    AccountDeletionServiceBase$messageJson = {
  '.dekki.card.v1.DeleteAccountRequest': DeleteAccountRequest$json,
  '.dekki.card.v1.DeleteAccountResponse': DeleteAccountResponse$json,
  '.dekki.card.v1.AccountDeletionStatus': AccountDeletionStatus$json,
  '.dekki.card.v1.GetAccountDeletionStatusRequest':
      GetAccountDeletionStatusRequest$json,
  '.dekki.card.v1.GetAccountDeletionStatusResponse':
      GetAccountDeletionStatusResponse$json,
};

/// Descriptor for `AccountDeletionService`. Decode as a `google.protobuf.ServiceDescriptorProto`.
final $typed_data.Uint8List accountDeletionServiceDescriptor = $convert.base64Decode(
    'ChZBY2NvdW50RGVsZXRpb25TZXJ2aWNlEloKDURlbGV0ZUFjY291bnQSIy5kZWtraS5jYXJkLn'
    'YxLkRlbGV0ZUFjY291bnRSZXF1ZXN0GiQuZGVra2kuY2FyZC52MS5EZWxldGVBY2NvdW50UmVz'
    'cG9uc2USewoYR2V0QWNjb3VudERlbGV0aW9uU3RhdHVzEi4uZGVra2kuY2FyZC52MS5HZXRBY2'
    'NvdW50RGVsZXRpb25TdGF0dXNSZXF1ZXN0Gi8uZGVra2kuY2FyZC52MS5HZXRBY2NvdW50RGVs'
    'ZXRpb25TdGF0dXNSZXNwb25zZQ==');
