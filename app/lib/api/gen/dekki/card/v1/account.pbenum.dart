//
//  Generated code. Do not modify.
//  source: dekki/card/v1/account.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:core' as $core;

import 'package:protobuf/protobuf.dart' as $pb;

/// Stages of deleting an account and its table memberships.
class AccountDeletionPhase extends $pb.ProtobufEnum {
  static const AccountDeletionPhase ACCOUNT_DELETION_PHASE_UNSPECIFIED =
      AccountDeletionPhase._(
          0, _omitEnumNames ? '' : 'ACCOUNT_DELETION_PHASE_UNSPECIFIED');
  static const AccountDeletionPhase ACCOUNT_DELETION_PHASE_PENDING =
      AccountDeletionPhase._(
          1, _omitEnumNames ? '' : 'ACCOUNT_DELETION_PHASE_PENDING');
  static const AccountDeletionPhase ACCOUNT_DELETION_PHASE_RETIRED =
      AccountDeletionPhase._(
          2, _omitEnumNames ? '' : 'ACCOUNT_DELETION_PHASE_RETIRED');
  static const AccountDeletionPhase ACCOUNT_DELETION_PHASE_COMPLETE =
      AccountDeletionPhase._(
          3, _omitEnumNames ? '' : 'ACCOUNT_DELETION_PHASE_COMPLETE');

  static const $core.List<AccountDeletionPhase> values = <AccountDeletionPhase>[
    ACCOUNT_DELETION_PHASE_UNSPECIFIED,
    ACCOUNT_DELETION_PHASE_PENDING,
    ACCOUNT_DELETION_PHASE_RETIRED,
    ACCOUNT_DELETION_PHASE_COMPLETE,
  ];

  static final $core.Map<$core.int, AccountDeletionPhase> _byValue =
      $pb.ProtobufEnum.initByValue(values);
  static AccountDeletionPhase? valueOf($core.int value) => _byValue[value];

  const AccountDeletionPhase._($core.int v, $core.String n) : super(v, n);
}

/// Stages of linking a guest to an existing identity.
class AccountLinkPhase extends $pb.ProtobufEnum {
  static const AccountLinkPhase ACCOUNT_LINK_PHASE_UNSPECIFIED =
      AccountLinkPhase._(
          0, _omitEnumNames ? '' : 'ACCOUNT_LINK_PHASE_UNSPECIFIED');
  static const AccountLinkPhase ACCOUNT_LINK_PHASE_PENDING =
      AccountLinkPhase._(1, _omitEnumNames ? '' : 'ACCOUNT_LINK_PHASE_PENDING');
  static const AccountLinkPhase ACCOUNT_LINK_PHASE_NEEDS_RESOLUTION =
      AccountLinkPhase._(
          2, _omitEnumNames ? '' : 'ACCOUNT_LINK_PHASE_NEEDS_RESOLUTION');
  static const AccountLinkPhase ACCOUNT_LINK_PHASE_COMPLETE =
      AccountLinkPhase._(
          3, _omitEnumNames ? '' : 'ACCOUNT_LINK_PHASE_COMPLETE');

  static const $core.List<AccountLinkPhase> values = <AccountLinkPhase>[
    ACCOUNT_LINK_PHASE_UNSPECIFIED,
    ACCOUNT_LINK_PHASE_PENDING,
    ACCOUNT_LINK_PHASE_NEEDS_RESOLUTION,
    ACCOUNT_LINK_PHASE_COMPLETE,
  ];

  static final $core.Map<$core.int, AccountLinkPhase> _byValue =
      $pb.ProtobufEnum.initByValue(values);
  static AccountLinkPhase? valueOf($core.int value) => _byValue[value];

  const AccountLinkPhase._($core.int v, $core.String n) : super(v, n);
}

/// Which of the conflicting table memberships to keep.
class KeepAccountLinkMembership extends $pb.ProtobufEnum {
  static const KeepAccountLinkMembership
      KEEP_ACCOUNT_LINK_MEMBERSHIP_UNSPECIFIED = KeepAccountLinkMembership._(
          0, _omitEnumNames ? '' : 'KEEP_ACCOUNT_LINK_MEMBERSHIP_UNSPECIFIED');
  static const KeepAccountLinkMembership KEEP_ACCOUNT_LINK_MEMBERSHIP_GUEST =
      KeepAccountLinkMembership._(
          1, _omitEnumNames ? '' : 'KEEP_ACCOUNT_LINK_MEMBERSHIP_GUEST');
  static const KeepAccountLinkMembership KEEP_ACCOUNT_LINK_MEMBERSHIP_ACCOUNT =
      KeepAccountLinkMembership._(
          2, _omitEnumNames ? '' : 'KEEP_ACCOUNT_LINK_MEMBERSHIP_ACCOUNT');

  static const $core.List<KeepAccountLinkMembership> values =
      <KeepAccountLinkMembership>[
    KEEP_ACCOUNT_LINK_MEMBERSHIP_UNSPECIFIED,
    KEEP_ACCOUNT_LINK_MEMBERSHIP_GUEST,
    KEEP_ACCOUNT_LINK_MEMBERSHIP_ACCOUNT,
  ];

  static final $core.Map<$core.int, KeepAccountLinkMembership> _byValue =
      $pb.ProtobufEnum.initByValue(values);
  static KeepAccountLinkMembership? valueOf($core.int value) => _byValue[value];

  const KeepAccountLinkMembership._($core.int v, $core.String n) : super(v, n);
}

const _omitEnumNames = $core.bool.fromEnvironment('protobuf.omit_enum_names');
