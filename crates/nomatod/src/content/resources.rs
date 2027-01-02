use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};

use super::{
    Artifact, ContentBundle, Enemy, Id, Level, MusicScore, Operator, ValidationErrors, Weapon,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceKind {
    Operator,
    Weapon,
    Artifact,
    Enemy,
    Level,
    Music,
    Localization,
}

impl fmt::Display for ResourceKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{self:?}")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceReadError {
    pub path: String,
    pub message: String,
}

impl fmt::Display for ResourceReadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.path, self.message)
    }
}

impl Error for ResourceReadError {}

#[derive(Debug)]
pub enum ResourceError {
    Read(ResourceReadError),
    Json {
        path: String,
        source: serde_json::Error,
    },
    Validation {
        path: String,
        errors: ValidationErrors,
    },
    Missing {
        kind: ResourceKind,
        id: Id,
    },
}

impl fmt::Display for ResourceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(error) => write!(formatter, "resource read failed: {error}"),
            Self::Json { path, source } => {
                write!(formatter, "invalid resource JSON at {path}: {source}")
            }
            Self::Validation { path, errors } => {
                write!(formatter, "invalid resources at {path}:\n{errors}")
            }
            Self::Missing { kind, id } => write!(formatter, "missing {kind} resource `{}`", id.0),
        }
    }
}

impl Error for ResourceError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read(error) => Some(error),
            Self::Json { source, .. } => Some(source),
            Self::Validation { errors, .. } => Some(errors),
            Self::Missing { .. } => None,
        }
    }
}

pub trait ResourceSource {
    fn read(&self, logical_path: &str) -> Result<Vec<u8>, ResourceReadError>;
}

#[derive(Debug, Clone)]
pub struct DirectorySource {
    root: PathBuf,
}

impl DirectorySource {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
}

impl ResourceSource for DirectorySource {
    fn read(&self, logical_path: &str) -> Result<Vec<u8>, ResourceReadError> {
        validate_logical_path(logical_path)?;
        let path = self.root.join(logical_path);
        fs::read(&path).map_err(|error| ResourceReadError {
            path: path.display().to_string(),
            message: error.to_string(),
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct ResourcePack {
    entries: BTreeMap<String, Vec<u8>>,
}

impl ResourcePack {
    pub fn from_entries(
        entries: impl IntoIterator<Item = (String, Vec<u8>)>,
    ) -> Result<Self, ResourceReadError> {
        let mut packed = BTreeMap::new();
        for (path, data) in entries {
            validate_logical_path(&path)?;
            packed.insert(path, data);
        }
        Ok(Self { entries: packed })
    }

    pub fn from_directory(root: impl AsRef<Path>) -> Result<Self, ResourceReadError> {
        let root = root.as_ref();
        let mut entries = BTreeMap::new();
        collect_directory(root, root, &mut entries)?;
        Ok(Self { entries })
    }
}

impl ResourceSource for ResourcePack {
    fn read(&self, logical_path: &str) -> Result<Vec<u8>, ResourceReadError> {
        validate_logical_path(logical_path)?;
        self.entries
            .get(logical_path)
            .cloned()
            .ok_or_else(|| ResourceReadError {
                path: logical_path.to_owned(),
                message: "resource is absent from pack".to_owned(),
            })
    }
}

#[derive(Debug, Clone)]
pub struct ResourceRegistry<S> {
    source: S,
    bundle: ContentBundle,
    operators: BTreeMap<Id, usize>,
    weapons: BTreeMap<Id, usize>,
    artifacts: BTreeMap<Id, usize>,
    enemies: BTreeMap<Id, usize>,
    levels: BTreeMap<Id, usize>,
    music: BTreeMap<Id, usize>,
}

impl<S: ResourceSource> ResourceRegistry<S> {
    pub fn from_source(source: S, content_path: &str) -> Result<Self, ResourceError> {
        let data = source.read(content_path).map_err(ResourceError::Read)?;
        let bundle: ContentBundle =
            serde_json::from_slice(&data).map_err(|source| ResourceError::Json {
                path: content_path.to_owned(),
                source,
            })?;
        bundle
            .validate()
            .map_err(|errors| ResourceError::Validation {
                path: content_path.to_owned(),
                errors,
            })?;
        let operators = bundle
            .operators
            .iter()
            .enumerate()
            .map(|(index, value)| (value.id.clone(), index))
            .collect();
        let weapons = bundle
            .weapons
            .iter()
            .enumerate()
            .map(|(index, value)| (value.id.clone(), index))
            .collect();
        let artifacts = bundle
            .artifacts
            .iter()
            .enumerate()
            .map(|(index, value)| (value.id.clone(), index))
            .collect();
        let enemies = bundle
            .enemies
            .iter()
            .enumerate()
            .map(|(index, value)| (value.id.clone(), index))
            .collect();
        let levels = bundle
            .levels
            .iter()
            .enumerate()
            .map(|(index, value)| (value.id.clone(), index))
            .collect();
        let music = bundle
            .music
            .iter()
            .enumerate()
            .map(|(index, value)| (value.id.clone(), index))
            .collect();
        Ok(Self {
            source,
            bundle,
            operators,
            weapons,
            artifacts,
            enemies,
            levels,
            music,
        })
    }

    pub fn bundle(&self) -> &ContentBundle {
        &self.bundle
    }

    pub fn source(&self) -> &S {
        &self.source
    }

    pub fn operator(&self, id: &Id) -> Result<&Operator, ResourceError> {
        self.operators
            .get(id)
            .map(|index| &self.bundle.operators[*index])
            .ok_or_else(|| missing(ResourceKind::Operator, id))
    }

    pub fn weapon(&self, id: &Id) -> Result<&Weapon, ResourceError> {
        self.weapons
            .get(id)
            .map(|index| &self.bundle.weapons[*index])
            .ok_or_else(|| missing(ResourceKind::Weapon, id))
    }

    pub fn artifact(&self, id: &Id) -> Result<&Artifact, ResourceError> {
        self.artifacts
            .get(id)
            .map(|index| &self.bundle.artifacts[*index])
            .ok_or_else(|| missing(ResourceKind::Artifact, id))
    }

    pub fn enemy(&self, id: &Id) -> Result<&Enemy, ResourceError> {
        self.enemies
            .get(id)
            .map(|index| &self.bundle.enemies[*index])
            .ok_or_else(|| missing(ResourceKind::Enemy, id))
    }

    pub fn level(&self, id: &Id) -> Result<&Level, ResourceError> {
        self.levels
            .get(id)
            .map(|index| &self.bundle.levels[*index])
            .ok_or_else(|| missing(ResourceKind::Level, id))
    }

    pub fn music(&self, id: &Id) -> Result<&MusicScore, ResourceError> {
        self.music
            .get(id)
            .map(|index| &self.bundle.music[*index])
            .ok_or_else(|| missing(ResourceKind::Music, id))
    }

    pub fn localized(&self, language: &str, key: &str) -> Result<&str, ResourceError> {
        self.bundle
            .localizations
            .iter()
            .find(|catalog| catalog.language == language)
            .and_then(|catalog| catalog.entries.get(key))
            .map(String::as_str)
            .ok_or_else(|| missing(ResourceKind::Localization, &Id(format!("{language}/{key}"))))
    }
}

impl ResourceRegistry<DirectorySource> {
    pub fn from_directory(
        root: impl Into<PathBuf>,
        content_path: &str,
    ) -> Result<Self, ResourceError> {
        Self::from_source(DirectorySource::new(root), content_path)
    }
}

impl ResourceRegistry<ResourcePack> {
    pub fn from_pack(pack: ResourcePack, content_path: &str) -> Result<Self, ResourceError> {
        Self::from_source(pack, content_path)
    }
}

fn missing(kind: ResourceKind, id: &Id) -> ResourceError {
    ResourceError::Missing {
        kind,
        id: id.clone(),
    }
}

fn validate_logical_path(path: &str) -> Result<(), ResourceReadError> {
    let invalid = path.is_empty()
        || path.starts_with('/')
        || path.contains('\\')
        || path.contains(':')
        || path
            .split('/')
            .any(|component| component.is_empty() || component == "." || component == "..")
        || has_raster_extension(path);
    if invalid {
        Err(ResourceReadError {
            path: path.to_owned(),
            message: "invalid, traversing, absolute, or raster resource path".to_owned(),
        })
    } else {
        Ok(())
    }
}

fn has_raster_extension(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".bmp", ".gif", ".tga", ".webp"]
        .iter()
        .any(|extension| lower.ends_with(extension))
}

fn collect_directory(
    root: &Path,
    directory: &Path,
    entries: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), ResourceReadError> {
    let files = fs::read_dir(directory).map_err(|error| ResourceReadError {
        path: directory.display().to_string(),
        message: error.to_string(),
    })?;
    for file in files {
        let file = file.map_err(|error| ResourceReadError {
            path: directory.display().to_string(),
            message: error.to_string(),
        })?;
        let path = file.path();
        if path.is_dir() {
            collect_directory(root, &path, entries)?;
            continue;
        }
        let relative = path.strip_prefix(root).map_err(|error| ResourceReadError {
            path: path.display().to_string(),
            message: error.to_string(),
        })?;
        let logical = relative
            .components()
            .map(|component| match component {
                Component::Normal(value) => Ok(value.to_string_lossy().into_owned()),
                _ => Err(ResourceReadError {
                    path: path.display().to_string(),
                    message: "invalid resource path component".to_owned(),
                }),
            })
            .collect::<Result<Vec<_>, _>>()?
            .join("/");
        validate_logical_path(&logical)?;
        let data = fs::read(&path).map_err(|error| ResourceReadError {
            path: path.display().to_string(),
            message: error.to_string(),
        })?;
        entries.insert(logical, data);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{
        DamageType, EnemyMovement, EnemyMovementKind, EnemySpawn, Envelope, FmOperator, FmPatch,
        GaitStyle, MusicCommand, MusicInstruction, OperatorRole, Rect, ShapeStyle, SpawnTrigger,
        TriggerZone, Vec2, VectorAppearance, VectorShape,
    };

    fn appearance() -> VectorAppearance {
        VectorAppearance {
            shapes: vec![VectorShape::Circle {
                center: Vec2 { x: 0.0, y: 0.0 },
                radius: 1.0,
                style: ShapeStyle {
                    fill: Some([1.0, 1.0, 1.0, 1.0]),
                    stroke: None,
                    stroke_width: 0.0,
                },
            }],
        }
    }

    fn valid_bundle() -> ContentBundle {
        let roles = [
            OperatorRole::Marksman,
            OperatorRole::Mage,
            OperatorRole::Bombardier,
            OperatorRole::Fighter,
            OperatorRole::Roboticist,
            OperatorRole::General,
        ];
        let operators = roles
            .into_iter()
            .enumerate()
            .map(|(index, role)| Operator {
                id: Id(format!("operator.op{index}")),
                name: format!("operator.op{index}.name"),
                description: format!("operator.op{index}.description"),
                age: 20,
                role,
                quotes: Vec::new(),
                movement: crate::content::MovementProfile {
                    run_speed: 8.0,
                    ground_acceleration: 50.0,
                    air_control: 0.5,
                    jump_speed: 12.0,
                    gait: GaitStyle::Balanced,
                },
                damage_specialization: DamageType::Kinetic,
                starting_artifacts: Vec::new(),
                appearance: appearance(),
            })
            .collect::<Vec<_>>();
        let mut entries = BTreeMap::new();
        for operator in &operators {
            entries.insert(operator.name.clone(), operator.name.clone());
            entries.insert(operator.description.clone(), operator.description.clone());
        }
        entries.insert("enemy.test.name".to_owned(), "Enemy".to_owned());
        entries.insert("level.test.title".to_owned(), "Level".to_owned());
        entries.insert("level.test.summary".to_owned(), "Summary".to_owned());
        ContentBundle {
            schema_version: 1,
            operators,
            weapons: Vec::new(),
            artifacts: Vec::new(),
            compatibility: Vec::new(),
            enemies: vec![Enemy {
                id: Id("enemy.test".to_owned()),
                name: "enemy.test.name".to_owned(),
                boss: false,
                health: 10.0,
                movement: EnemyMovement {
                    kind: EnemyMovementKind::Ground,
                    speed: 1.0,
                    acceleration: 1.0,
                    jump_speed: None,
                },
                behavior: Default::default(),
                attacks: Vec::new(),
                appearance: appearance(),
                drops: Vec::new(),
            }],
            levels: vec![Level {
                id: Id("level.test".to_owned()),
                order: 1,
                title: "level.test.title".to_owned(),
                briefing: crate::content::Briefing {
                    summary: "level.test.summary".to_owned(),
                    intel: Vec::new(),
                },
                music_id: Id("music.test".to_owned()),
                bounds: Rect {
                    min: Vec2 { x: 0.0, y: 0.0 },
                    max: Vec2 { x: 10.0, y: 10.0 },
                },
                player_spawn: Vec2 { x: 0.0, y: 0.0 },
                visual_layers: Vec::new(),
                geometry: Vec::new(),
                spawns: vec![EnemySpawn {
                    enemy_id: Id("enemy.test".to_owned()),
                    position: Vec2 { x: 1.0, y: 1.0 },
                    count: 1,
                    first_tick: 0,
                    interval_ticks: 0,
                    trigger: SpawnTrigger::LevelStart,
                }],
                extraction: TriggerZone {
                    bounds: Rect {
                        min: Vec2 { x: 8.0, y: 0.0 },
                        max: Vec2 { x: 9.0, y: 2.0 },
                    },
                },
                rewards: Vec::new(),
                interactives: Vec::new(),
            }],
            localizations: vec![crate::content::Localization {
                language: "en".to_owned(),
                plural_rule: crate::content::PluralRule::English,
                entries,
            }],
            music: vec![MusicScore {
                id: Id("music.test".to_owned()),
                tempo_bpm: 120.0,
                loop_ticks: None,
                patches: vec![FmPatch {
                    id: Id("patch.test".to_owned()),
                    operators: (0..4)
                        .map(|_| FmOperator {
                            envelope: Envelope {
                                attack_seconds: 0.01,
                                decay_seconds: 0.1,
                                sustain_level: 0.5,
                                release_seconds: 0.1,
                            },
                            frequency_ratio: 1.0,
                            detune_cents: 0.0,
                            level: 0.5,
                        })
                        .collect(),
                    modulation: Vec::new(),
                }],
                instructions: vec![MusicInstruction {
                    tick: 0,
                    command: MusicCommand::End,
                }],
            }],
        }
    }

    fn pack(bundle: &ContentBundle) -> ResourcePack {
        ResourcePack::from_entries([(
            "content.json".to_owned(),
            serde_json::to_vec(bundle).unwrap(),
        )])
        .unwrap()
    }

    #[test]
    fn pack_loads_and_resolves_typed_ids_and_localization() {
        let registry = ResourceRegistry::from_pack(pack(&valid_bundle()), "content.json").unwrap();
        assert_eq!(
            registry
                .operator(&Id("operator.op0".to_owned()))
                .unwrap()
                .age,
            20
        );
        assert_eq!(
            registry.enemy(&Id("enemy.test".to_owned())).unwrap().health,
            10.0
        );
        assert_eq!(
            registry.level(&Id("level.test".to_owned())).unwrap().order,
            1
        );
        assert_eq!(
            registry
                .music(&Id("music.test".to_owned()))
                .unwrap()
                .tempo_bpm,
            120.0
        );
        assert_eq!(
            registry.localized("en", "level.test.title").unwrap(),
            "Level"
        );
        let error = registry
            .weapon(&Id("weapon.missing".to_owned()))
            .unwrap_err();
        assert!(error.to_string().contains("weapon.missing"));
    }

    #[test]
    fn directory_and_pack_backends_load_the_same_content() {
        let root = PathBuf::from("target/verification/resource_registry_test");
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("content.json"),
            serde_json::to_vec(&valid_bundle()).unwrap(),
        )
        .unwrap();
        let directory = ResourceRegistry::from_directory(&root, "content.json").unwrap();
        let packed = ResourceRegistry::from_pack(
            ResourcePack::from_directory(&root).unwrap(),
            "content.json",
        )
        .unwrap();
        assert_eq!(directory.bundle(), packed.bundle());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn broken_json_and_semantic_references_include_paths() {
        let invalid =
            ResourcePack::from_entries([("content.json".to_owned(), b"{".to_vec())]).unwrap();
        let error = ResourceRegistry::from_pack(invalid, "content.json").unwrap_err();
        assert!(error.to_string().contains("content.json"));
        let mut bundle = valid_bundle();
        bundle.levels[0].spawns[0].enemy_id = Id("enemy.missing".to_owned());
        let error = ResourceRegistry::from_pack(pack(&bundle), "content.json").unwrap_err();
        assert!(error.to_string().contains("levels[0].spawns[0].enemy_id"));
        assert!(error.to_string().contains("enemy.missing"));
    }

    #[test]
    fn traversal_and_raster_paths_are_rejected() {
        let source = DirectorySource::new("content");
        assert!(source.read("../secret.json").is_err());
        assert!(source.read("image.png").is_err());
        assert!(ResourcePack::from_entries([("image.png".to_owned(), Vec::new())]).is_err());
    }
}
