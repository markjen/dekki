//! The rule catalog: `GetRuleCatalog` content assembled from registered
//! modules and their versions.
//!
//! Each game module registers one [`ModuleInfo`] built from its own
//! `NAME` and `RULES_VERSION` constants, so the catalog can never drift
//! from the code that implements the rules. The wire response carries
//! only modules with a proto game; the scripted mini-game has none, so
//! it can never appear in a production catalog.

use dekki_proto::v1::{Game as ProtoGame, GameRules, GetRuleCatalogResponse, RuleOption};
use dekki_rules_core::GameModule;

/// One registered module's catalog entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModuleInfo {
    /// The module name, such as `"hearts"`.
    pub name: &'static str,
    /// The rules version the module pins for every hand.
    pub rules_version: u32,
    /// The fewest players the game takes.
    pub min_players: u32,
    /// The most players the game takes.
    pub max_players: u32,
    /// Whether the game uses betting.
    pub uses_betting: bool,
    /// The proto game, if this module is a production game. `None`
    /// keeps the module out of the wire response.
    pub proto_game: Option<ProtoGame>,
}

/// Build a catalog entry from a module's own name and rules version.
#[must_use]
pub fn module_info<M: GameModule>(
    min_players: u32,
    max_players: u32,
    uses_betting: bool,
    proto_game: Option<ProtoGame>,
) -> ModuleInfo {
    ModuleInfo {
        name: M::NAME,
        rules_version: M::RULES_VERSION,
        min_players,
        max_players,
        uses_betting,
        proto_game,
    }
}

/// The registered modules, in registration order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Catalog {
    entries: Vec<ModuleInfo>,
}

impl Catalog {
    /// An empty catalog.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Register one module, returning the catalog for chaining. A module
    /// registers at most once; registering the same name twice replaces
    /// the earlier entry.
    #[must_use]
    pub fn register(mut self, info: ModuleInfo) -> Self {
        if let Some(slot) = self.entries.iter_mut().find(|e| e.name == info.name) {
            *slot = info;
        } else {
            self.entries.push(info);
        }
        self
    }

    /// The registered entries, in registration order.
    #[must_use]
    pub fn entries(&self) -> &[ModuleInfo] {
        &self.entries
    }

    /// The catalog the service serves: every registered production
    /// module. The four real games register here when their modules
    /// land (#76 Hearts, #77 Big Two, #78 Euchre, #79 Hold'em); until
    /// then the production catalog is empty, and it never contains the
    /// testgame.
    #[must_use]
    pub fn production() -> Self {
        Self::new()
    }

    /// Production plus the scripted mini-game, for tests and local flows
    /// only. The testgame still never reaches the wire response: it has
    /// no proto game.
    #[cfg(feature = "testgame")]
    #[must_use]
    pub fn with_testgame() -> Self {
        Self::production().register(crate::testgame::info())
    }

    /// The wire response. Modules without a proto game are left out.
    #[must_use]
    pub fn to_response(&self) -> GetRuleCatalogResponse {
        GetRuleCatalogResponse {
            options: self
                .entries
                .iter()
                .filter_map(|info| {
                    let game = info.proto_game?;
                    Some(RuleOption {
                        defaults: Some(GameRules {
                            game: game as i32,
                            rules_version: info.rules_version.to_string(),
                            settings: None,
                        }),
                        min_players: info.min_players,
                        max_players: info.max_players,
                        uses_betting: info.uses_betting,
                    })
                })
                .collect(),
        }
    }
}
