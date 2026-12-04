//! Strongly typed identifiers.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

macro_rules! uuid_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
        #[serde(transparent)]
        pub struct $name(pub Uuid);

        // No `Default` on purpose: a default that is a fresh random id would
        // silently invent ids (e.g. via `#[serde(default)]`).
        #[allow(clippy::new_without_default)]
        impl $name {
            /// A new random id.
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        /// Parses the `Display` form, so ids can travel in URLs (app routes).
        impl FromStr for $name {
            type Err = uuid::Error;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Uuid::parse_str(s).map(Self)
            }
        }
    };
}

macro_rules! string_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl $name {
            pub fn new(id: impl Into<String>) -> Self {
                Self(id.into())
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        /// Any text is a valid id here; it can travel in URLs like the uuid ids.
        impl FromStr for $name {
            type Err = std::convert::Infallible;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Ok(Self(s.to_string()))
            }
        }
    };
}

uuid_id!(
    /// A player in the persistent roster.
    PlayerId
);
uuid_id!(
    /// A team (or individual) within one game.
    TeamId
);
uuid_id!(
    /// A game.
    GameId
);
string_id!(
    /// A rule-set preset. Built-ins use fixed ids; custom presets use a UUID string.
    PresetId
);
string_id!(
    /// A book type within a rule set, e.g. "clean", "dirty", "wild", "fives".
    BookTypeId
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_ids_round_trip_through_strings() {
        let id = GameId::new();
        assert_eq!(id.to_string().parse::<GameId>().unwrap(), id);
        assert!("not-a-uuid".parse::<GameId>().is_err());
    }

    #[test]
    fn string_ids_round_trip_through_strings() {
        let id = PresetId::new("builtin-hkf");
        assert_eq!(id.to_string().parse::<PresetId>(), Ok(id));
    }
}
