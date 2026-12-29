use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::content::{Localization, PluralRule};

#[derive(Debug)]
pub enum LocalizationError {
    Read {
        path: PathBuf,
        source: io::Error,
    },
    Json {
        path: PathBuf,
        source: serde_json::Error,
    },
    DuplicateLanguage(String),
    MissingLanguage(String),
    MissingFallback,
    MissingKey {
        language: String,
        key: String,
    },
    MissingArgument(String),
    InvalidTemplate(String),
}

impl fmt::Display for LocalizationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, source } => write!(
                formatter,
                "failed to read locale {}: {source}",
                path.display()
            ),
            Self::Json { path, source } => write!(
                formatter,
                "invalid locale JSON {}: {source}",
                path.display()
            ),
            Self::DuplicateLanguage(language) => write!(formatter, "duplicate locale `{language}`"),
            Self::MissingLanguage(language) => write!(formatter, "unknown locale `{language}`"),
            Self::MissingFallback => write!(formatter, "missing required `en` locale"),
            Self::MissingKey { language, key } => {
                write!(formatter, "missing translation `{key}` for `{language}`")
            }
            Self::MissingArgument(argument) => {
                write!(formatter, "missing format argument `{argument}`")
            }
            Self::InvalidTemplate(template) => {
                write!(formatter, "invalid localization template `{template}`")
            }
        }
    }
}

impl Error for LocalizationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read { source, .. } => Some(source),
            Self::Json { source, .. } => Some(source),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Localizer {
    active: String,
    catalogs: BTreeMap<String, Localization>,
}

impl Localizer {
    pub fn from_catalogs(
        catalogs: impl IntoIterator<Item = Localization>,
    ) -> Result<Self, LocalizationError> {
        let mut indexed = BTreeMap::new();
        for catalog in catalogs {
            let language = catalog.language.clone();
            if indexed.insert(language.clone(), catalog).is_some() {
                return Err(LocalizationError::DuplicateLanguage(language));
            }
        }
        if !indexed.contains_key("en") {
            return Err(LocalizationError::MissingFallback);
        }
        Ok(Self {
            active: "en".to_owned(),
            catalogs: indexed,
        })
    }

    pub fn from_json_catalog(input: &str) -> Result<Self, LocalizationError> {
        let catalog = serde_json::from_str(input).map_err(|source| LocalizationError::Json {
            path: PathBuf::from("<memory>"),
            source,
        })?;
        Self::from_catalogs([catalog])
    }

    pub fn load_catalog(path: impl AsRef<Path>) -> Result<Localization, LocalizationError> {
        let path = path.as_ref();
        let input = fs::read_to_string(path).map_err(|source| LocalizationError::Read {
            path: path.to_owned(),
            source,
        })?;
        serde_json::from_str(&input).map_err(|source| LocalizationError::Json {
            path: path.to_owned(),
            source,
        })
    }

    pub fn add_catalog(&mut self, catalog: Localization) -> Result<(), LocalizationError> {
        let language = catalog.language.clone();
        if self.catalogs.contains_key(&language) {
            return Err(LocalizationError::DuplicateLanguage(language));
        }
        self.catalogs.insert(language, catalog);
        Ok(())
    }

    pub fn set_language(&mut self, language: &str) -> Result<(), LocalizationError> {
        if !self.catalogs.contains_key(language) {
            return Err(LocalizationError::MissingLanguage(language.to_owned()));
        }
        self.active = language.to_owned();
        Ok(())
    }

    pub fn active_language(&self) -> &str {
        &self.active
    }

    pub fn available_languages(&self) -> impl Iterator<Item = &str> {
        self.catalogs.keys().map(String::as_str)
    }

    pub fn text(&self, key: &str) -> Result<&str, LocalizationError> {
        let active = self
            .catalogs
            .get(&self.active)
            .ok_or_else(|| LocalizationError::MissingLanguage(self.active.clone()))?;
        if let Some(value) = active.entries.get(key) {
            return Ok(value);
        }
        if self.active != "en" {
            if let Some(value) = self
                .catalogs
                .get("en")
                .and_then(|catalog| catalog.entries.get(key))
            {
                return Ok(value);
            }
        }
        Err(LocalizationError::MissingKey {
            language: self.active.clone(),
            key: key.to_owned(),
        })
    }

    pub fn format(
        &self,
        key: &str,
        arguments: &BTreeMap<String, String>,
    ) -> Result<String, LocalizationError> {
        format_template(self.text(key)?, arguments)
    }

    pub fn plural(
        &self,
        base_key: &str,
        count: u64,
        arguments: &BTreeMap<String, String>,
    ) -> Result<String, LocalizationError> {
        let rule = self
            .catalogs
            .get(&self.active)
            .map(|catalog| catalog.plural_rule)
            .unwrap_or(PluralRule::English);
        let category = rule.category(count);
        let key = format!("{base_key}.{}", category.suffix());
        let key = if self.text(&key).is_ok() || category.suffix() == "other" {
            key
        } else {
            format!("{base_key}.other")
        };
        let mut arguments = arguments.clone();
        arguments.insert("count".to_owned(), count.to_string());
        self.format(&key, &arguments)
    }

    pub fn validate_keys<'a>(
        &self,
        keys: impl IntoIterator<Item = &'a str>,
    ) -> Result<(), Vec<LocalizationError>> {
        let keys: Vec<&str> = keys.into_iter().collect();
        let mut errors = Vec::new();
        for catalog in self.catalogs.values() {
            for key in &keys {
                if !catalog.entries.contains_key(*key) {
                    errors.push(LocalizationError::MissingKey {
                        language: catalog.language.clone(),
                        key: (*key).to_owned(),
                    });
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

fn format_template(
    template: &str,
    arguments: &BTreeMap<String, String>,
) -> Result<String, LocalizationError> {
    let mut output = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        output.push_str(&rest[..open]);
        let after_open = &rest[open + 1..];
        let close = after_open
            .find('}')
            .ok_or_else(|| LocalizationError::InvalidTemplate(template.to_owned()))?;
        let name = &after_open[..close];
        if name.is_empty() || name.contains('{') {
            return Err(LocalizationError::InvalidTemplate(template.to_owned()));
        }
        let value = arguments
            .get(name)
            .ok_or_else(|| LocalizationError::MissingArgument(name.to_owned()))?;
        output.push_str(value);
        rest = &after_open[close + 1..];
    }
    if rest.contains('}') {
        return Err(LocalizationError::InvalidTemplate(template.to_owned()));
    }
    output.push_str(rest);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENGLISH: &str = include_str!("../content/locales/en.json");

    fn english() -> Localizer {
        Localizer::from_json_catalog(ENGLISH).unwrap()
    }

    #[test]
    fn english_catalog_covers_ui_operators_and_formatting() {
        let localizer = english();
        localizer
            .validate_keys([
                "ui.main_menu.start",
                "ui.briefing.unknown",
                "ui.hud.health",
                "operator.arden.name",
                "operator.rin.description",
                "artifact.feedback.specialized",
            ])
            .unwrap();
        let arguments = BTreeMap::from([("name".to_owned(), "Arden".to_owned())]);
        assert_eq!(
            localizer
                .format("ui.operator_selected", &arguments)
                .unwrap(),
            "Selected operator: Arden"
        );
    }

    #[test]
    fn english_plurals_select_one_and_other() {
        let localizer = english();
        assert_eq!(
            localizer
                .plural("inventory.artifacts", 1, &BTreeMap::new())
                .unwrap(),
            "1 artifact"
        );
        assert_eq!(
            localizer
                .plural("inventory.artifacts", 3, &BTreeMap::new())
                .unwrap(),
            "3 artifacts"
        );
    }

    #[test]
    fn additional_language_is_added_entirely_from_data() {
        let mut localizer = english();
        let russian: Localization = serde_json::from_str(
            r#"{
                "language":"ru",
                "plural_rule":"slavic",
                "entries":{
                    "inventory.artifacts.one":"{count} артефакт",
                    "inventory.artifacts.few":"{count} артефакта",
                    "inventory.artifacts.many":"{count} артефактов",
                    "inventory.artifacts.other":"{count} артефакта"
                }
            }"#,
        )
        .unwrap();
        localizer.add_catalog(russian).unwrap();
        localizer.set_language("ru").unwrap();
        assert_eq!(
            localizer
                .plural("inventory.artifacts", 1, &BTreeMap::new())
                .unwrap(),
            "1 артефакт"
        );
        assert_eq!(
            localizer
                .plural("inventory.artifacts", 3, &BTreeMap::new())
                .unwrap(),
            "3 артефакта"
        );
        assert_eq!(
            localizer
                .plural("inventory.artifacts", 5, &BTreeMap::new())
                .unwrap(),
            "5 артефактов"
        );
        assert_eq!(
            localizer.text("ui.main_menu.start").unwrap(),
            "Start operation"
        );
    }

    #[test]
    fn missing_keys_arguments_and_languages_are_diagnostic() {
        let mut localizer = english();
        assert!(matches!(
            localizer.text("missing.key"),
            Err(LocalizationError::MissingKey { .. })
        ));
        assert!(matches!(
            localizer.format("ui.operator_selected", &BTreeMap::new()),
            Err(LocalizationError::MissingArgument(_))
        ));
        assert!(matches!(
            localizer.set_language("unknown"),
            Err(LocalizationError::MissingLanguage(_))
        ));
        localizer
            .add_catalog(Localization {
                language: "fr".to_owned(),
                plural_rule: PluralRule::AlwaysOther,
                entries: BTreeMap::new(),
            })
            .unwrap();
        assert!(localizer.validate_keys(["ui.main_menu.start"]).is_err());
    }
}
