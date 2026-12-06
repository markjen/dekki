//! Serde helper that stores a `BTreeMap` as a list of `[key, value]` pairs.
//!
//! JSON object keys must be strings, so a map keyed by a struct (such as
//! a principal) has no JSON object form. Use
//! `#[serde(with = "crate::serde_pairs")]` on such a field; maps keyed by
//! integers or integer newtypes don't need it (#276).

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Serialize `map` as a sequence of `(key, value)` pairs, in key order.
///
/// # Errors
///
/// Returns the serializer's error.
pub fn serialize<K: Serialize, V: Serialize, S: Serializer>(
    map: &BTreeMap<K, V>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(map.iter())
}

/// Deserialize a map stored by [`serialize`]. A repeated key keeps the
/// last value, as a map would.
///
/// # Errors
///
/// Returns the deserializer's error.
pub fn deserialize<'de, K, V, D>(deserializer: D) -> Result<BTreeMap<K, V>, D::Error>
where
    K: Deserialize<'de> + Ord,
    V: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Ok(Vec::<(K, V)>::deserialize(deserializer)?
        .into_iter()
        .collect())
}
