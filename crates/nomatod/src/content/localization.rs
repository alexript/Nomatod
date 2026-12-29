use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluralRule {
    #[default]
    English,
    Slavic,
    AlwaysOther,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluralCategory {
    One,
    Few,
    Many,
    Other,
}

impl PluralCategory {
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::One => "one",
            Self::Few => "few",
            Self::Many => "many",
            Self::Other => "other",
        }
    }
}

impl PluralRule {
    pub fn category(self, count: u64) -> PluralCategory {
        match self {
            Self::English if count == 1 => PluralCategory::One,
            Self::English => PluralCategory::Other,
            Self::Slavic if count % 10 == 1 && count % 100 != 11 => PluralCategory::One,
            Self::Slavic
                if (2..=4).contains(&(count % 10)) && !(12..=14).contains(&(count % 100)) =>
            {
                PluralCategory::Few
            }
            Self::Slavic => PluralCategory::Many,
            Self::AlwaysOther => PluralCategory::Other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Localization {
    pub language: String,
    #[serde(default)]
    pub plural_rule: PluralRule,
    pub entries: BTreeMap<String, String>,
}
