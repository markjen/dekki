/// Public entry point for the `dekki` Dart starter client (#96).
/// The generated message types live under lib/src/gen; re-export the ones
/// the client surface uses so callers do not import generated paths directly.
library;

export 'src/client.dart';
export 'src/gen/dekki/card/v1/commands.pb.dart'
    show
        AdjustKind,
        AdjustStack,
        BulkAdjustStack,
        ApplyCommandRequest,
        ApplyCommandRequest_Command,
        ApplyCommandResponse,
        SetReady,
        TurnCommand;
export 'src/gen/dekki/card/v1/common.pb.dart'
    show Card, CardList, ErrorInfo, Game, Phase, Rank, Suit;
export 'src/gen/dekki/card/v1/hearts.pb.dart' show HeartsCommand;
export 'src/gen/dekki/card/v1/history.pb.dart'
    show
        ChipEntry,
        ChipEntryKind,
        EventView,
        GetHandRequest,
        GetHandResponse,
        EventView_Event,
        HandOutcome,
        HandSummary,
        ListChipEntriesRequest,
        ListChipEntriesResponse,
        ListHandsRequest,
        ListHandsResponse,
        ListMySessionsRequest,
        ListMySessionsResponse,
        ReadEventsResponse,
        SessionSummary;
export 'src/gen/dekki/card/v1/table.pb.dart'
    show
        BlockMemberRequest,
        BlockMemberResponse,
        CreateSessionResponse,
        GameRules,
        GetRuleCatalogResponse,
        GetSessionResponse,
        JoinSessionResponse,
        ReportNameRequest,
        ReportNameResponse,
        ReportReason,
        ResolveInviteResponse,
        SessionView,
        UnblockMemberRequest,
        UnblockMemberResponse;
export 'src/hearts_bot.dart';
