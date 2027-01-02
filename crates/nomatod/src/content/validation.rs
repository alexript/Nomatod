use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

use super::{
    ArtifactEffect, ContentBundle, Id, MusicCommand, Projectile, Rect, ShapeStyle, TextKey, Vec2,
    VectorAppearance, VectorShape,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentError {
    pub path: String,
    pub message: String,
}

impl fmt::Display for ContentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.path, self.message)
    }
}

impl Error for ContentError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationErrors {
    errors: Vec<ContentError>,
}

impl ValidationErrors {
    pub fn errors(&self) -> &[ContentError] {
        &self.errors
    }

    pub fn into_errors(self) -> Vec<ContentError> {
        self.errors
    }
}

impl fmt::Display for ValidationErrors {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, error) in self.errors.iter().enumerate() {
            if index > 0 {
                writeln!(formatter)?;
            }
            write!(formatter, "{error}")?;
        }
        Ok(())
    }
}

impl Error for ValidationErrors {}

impl ContentBundle {
    pub fn validate(&self) -> Result<(), ValidationErrors> {
        let mut validator = Validator::default();
        validator.validate(self);
        if validator.errors.is_empty() {
            Ok(())
        } else {
            Err(ValidationErrors {
                errors: validator.errors,
            })
        }
    }
}

#[derive(Default)]
struct Validator {
    errors: Vec<ContentError>,
}

struct Indexes<'a> {
    operators: BTreeSet<&'a Id>,
    weapons: BTreeSet<&'a Id>,
    artifacts: BTreeSet<&'a Id>,
    enemies: BTreeSet<&'a Id>,
    music: BTreeSet<&'a Id>,
}

impl Validator {
    fn validate(&mut self, bundle: &ContentBundle) {
        if bundle.schema_version != 1 {
            self.error(
                "schema_version",
                format!("unsupported version {}; expected 1", bundle.schema_version),
            );
        }

        let _level_ids = self.index_ids(bundle.levels.iter().map(|item| &item.id), "levels");
        let indexes = Indexes {
            operators: self.index_ids(bundle.operators.iter().map(|item| &item.id), "operators"),
            weapons: self.index_ids(bundle.weapons.iter().map(|item| &item.id), "weapons"),
            artifacts: self.index_ids(bundle.artifacts.iter().map(|item| &item.id), "artifacts"),
            enemies: self.index_ids(bundle.enemies.iter().map(|item| &item.id), "enemies"),
            music: self.index_ids(bundle.music.iter().map(|item| &item.id), "music"),
        };

        self.validate_operators(bundle, &indexes);
        self.validate_weapons(bundle);
        self.validate_artifacts(bundle, &indexes);
        self.validate_compatibility(bundle, &indexes);
        self.validate_enemies(bundle, &indexes);
        self.validate_levels(bundle, &indexes);
        self.validate_music(bundle);
        self.validate_localizations(bundle);
    }

    fn index_ids<'a>(
        &mut self,
        ids: impl IntoIterator<Item = &'a Id>,
        path: &str,
    ) -> BTreeSet<&'a Id> {
        let mut indexed = BTreeSet::new();
        for (index, id) in ids.into_iter().enumerate() {
            let item_path = format!("{path}[{index}].id");
            self.id(id, &item_path);
            if !indexed.insert(id) {
                self.error(item_path, format!("duplicate id `{}`", id.0));
            }
        }
        indexed
    }

    fn validate_operators(&mut self, bundle: &ContentBundle, indexes: &Indexes<'_>) {
        if bundle.operators.len() != 6 {
            self.error(
                "operators",
                format!("expected 6 operators, found {}", bundle.operators.len()),
            );
        }
        let mut roles = [false; 6];
        for (index, operator) in bundle.operators.iter().enumerate() {
            let path = format!("operators[{index}]");
            if !(18..=24).contains(&operator.age) {
                self.error(format!("{path}.age"), "expected a value from 18 to 24");
            }
            let role = match operator.role {
                super::OperatorRole::Marksman => 0,
                super::OperatorRole::Mage => 1,
                super::OperatorRole::Bombardier => 2,
                super::OperatorRole::Fighter => 3,
                super::OperatorRole::Roboticist => 4,
                super::OperatorRole::General => 5,
            };
            if roles[role] {
                self.error(format!("{path}.role"), "duplicate operator role");
            }
            roles[role] = true;
            self.positive(
                operator.movement.run_speed,
                &format!("{path}.movement.run_speed"),
            );
            self.positive(
                operator.movement.ground_acceleration,
                &format!("{path}.movement.ground_acceleration"),
            );
            self.unit_interval(
                operator.movement.air_control,
                &format!("{path}.movement.air_control"),
            );
            self.positive(
                operator.movement.jump_speed,
                &format!("{path}.movement.jump_speed"),
            );
            self.appearance(&operator.appearance, &format!("{path}.appearance"));
            for (artifact_index, id) in operator.starting_artifacts.iter().enumerate() {
                self.reference(
                    id,
                    &indexes.artifacts,
                    &format!("{path}.starting_artifacts[{artifact_index}]"),
                    "artifact",
                );
            }
        }
    }

    fn validate_weapons(&mut self, bundle: &ContentBundle) {
        for (index, weapon) in bundle.weapons.iter().enumerate() {
            let path = format!("weapons[{index}]");
            self.non_negative(weapon.damage.amount, &format!("{path}.damage.amount"));
            if weapon.cooldown_ticks == 0 {
                self.error(
                    format!("{path}.cooldown_ticks"),
                    "expected a positive value",
                );
            }
            self.non_negative(weapon.energy_per_shot, &format!("{path}.energy_per_shot"));
            self.projectile(&weapon.projectile, &format!("{path}.projectile"));
        }
    }

    fn validate_artifacts(&mut self, bundle: &ContentBundle, indexes: &Indexes<'_>) {
        for (index, artifact) in bundle.artifacts.iter().enumerate() {
            let path = format!("artifacts[{index}]");
            if !(1..=5).contains(&artifact.quality) {
                self.error(format!("{path}.quality"), "expected a value from 1 to 5");
            }
            match &artifact.effect {
                ArtifactEffect::Weapon { weapon_id } => {
                    self.reference(
                        weapon_id,
                        &indexes.weapons,
                        &format!("{path}.effect.weapon_id"),
                        "weapon",
                    );
                }
                ArtifactEffect::Upgrade { modifiers } => {
                    if modifiers.is_empty() {
                        self.error(
                            format!("{path}.effect.modifiers"),
                            "expected at least one modifier",
                        );
                    }
                    for (modifier_index, modifier) in modifiers.iter().enumerate() {
                        self.finite(
                            modifier.value,
                            &format!("{path}.effect.modifiers[{modifier_index}].value"),
                        );
                    }
                }
            }
        }
    }

    fn validate_compatibility(&mut self, bundle: &ContentBundle, indexes: &Indexes<'_>) {
        let mut pairs = BTreeSet::new();
        for (index, compatibility) in bundle.compatibility.iter().enumerate() {
            let path = format!("compatibility[{index}]");
            self.reference(
                &compatibility.operator_id,
                &indexes.operators,
                &format!("{path}.operator_id"),
                "operator",
            );
            self.reference(
                &compatibility.artifact_id,
                &indexes.artifacts,
                &format!("{path}.artifact_id"),
                "artifact",
            );
            self.non_negative(compatibility.efficiency, &format!("{path}.efficiency"));
            if !pairs.insert((&compatibility.operator_id, &compatibility.artifact_id)) {
                self.error(path, "duplicate operator/artifact compatibility entry");
            }
        }
    }

    fn validate_enemies(&mut self, bundle: &ContentBundle, indexes: &Indexes<'_>) {
        for (index, enemy) in bundle.enemies.iter().enumerate() {
            let path = format!("enemies[{index}]");
            self.positive(enemy.health, &format!("{path}.health"));
            self.non_negative(enemy.movement.speed, &format!("{path}.movement.speed"));
            self.non_negative(
                enemy.movement.acceleration,
                &format!("{path}.movement.acceleration"),
            );
            if let Some(jump_speed) = enemy.movement.jump_speed {
                self.positive(jump_speed, &format!("{path}.movement.jump_speed"));
            }
            let behavior = enemy.behavior;
            self.non_negative(
                behavior.patrol_radius,
                &format!("{path}.behavior.patrol_radius"),
            );
            self.positive(behavior.gravity, &format!("{path}.behavior.gravity"));
            self.positive(
                behavior.max_fall_speed,
                &format!("{path}.behavior.max_fall_speed"),
            );
            self.positive(
                behavior.ai.detection_range,
                &format!("{path}.behavior.ai.detection_range"),
            );
            self.finite(
                behavior.ai.field_of_view_degrees,
                &format!("{path}.behavior.ai.field_of_view_degrees"),
            );
            if !(0.0..=360.0).contains(&behavior.ai.field_of_view_degrees) {
                self.error(
                    format!("{path}.behavior.ai.field_of_view_degrees"),
                    "expected a value from 0 to 360",
                );
            }
            for (ticks, field) in [
                (behavior.ai.memory_ticks, "memory_ticks"),
                (behavior.ai.telegraph_ticks, "telegraph_ticks"),
                (behavior.ai.attack_ticks, "attack_ticks"),
                (behavior.ai.hurt_ticks, "hurt_ticks"),
            ] {
                if ticks == 0 {
                    self.error(
                        format!("{path}.behavior.ai.{field}"),
                        "expected a positive value",
                    );
                }
            }
            self.appearance(&enemy.appearance, &format!("{path}.appearance"));
            for (attack_index, attack) in enemy.attacks.iter().enumerate() {
                let attack_path = format!("{path}.attacks[{attack_index}]");
                self.non_negative(
                    attack.damage.amount,
                    &format!("{attack_path}.damage.amount"),
                );
                if attack.cooldown_ticks == 0 {
                    self.error(
                        format!("{attack_path}.cooldown_ticks"),
                        "expected a positive value",
                    );
                }
                self.non_negative(attack.range, &format!("{attack_path}.range"));
                if let Some(projectile) = &attack.projectile {
                    self.projectile(projectile, &format!("{attack_path}.projectile"));
                }
            }
            for (drop_index, drop) in enemy.drops.iter().enumerate() {
                self.reference(
                    &drop.artifact_id,
                    &indexes.artifacts,
                    &format!("{path}.drops[{drop_index}].artifact_id"),
                    "artifact",
                );
                self.positive(drop.weight, &format!("{path}.drops[{drop_index}].weight"));
            }
        }
    }

    fn validate_levels(&mut self, bundle: &ContentBundle, indexes: &Indexes<'_>) {
        if bundle.levels.is_empty() {
            self.error("levels", "expected at least one level");
        }
        let mut orders = BTreeMap::new();
        let mut level_enemies = Vec::with_capacity(bundle.levels.len());
        let mut enemy_occurrences: BTreeMap<&Id, BTreeSet<usize>> = BTreeMap::new();

        for (index, level) in bundle.levels.iter().enumerate() {
            let path = format!("levels[{index}]");
            if let Some(previous) = orders.insert(level.order, index) {
                self.error(
                    format!("{path}.order"),
                    format!("duplicate order; already used by levels[{previous}]"),
                );
            }
            self.reference(
                &level.music_id,
                &indexes.music,
                &format!("{path}.music_id"),
                "music score",
            );
            self.rect(&level.bounds, &format!("{path}.bounds"));
            self.vec2(&level.player_spawn, &format!("{path}.player_spawn"));
            if !point_in_rect(level.player_spawn, level.bounds) {
                self.error(
                    format!("{path}.player_spawn"),
                    "player entrance must be inside level bounds",
                );
            }
            for (layer_index, layer) in level.visual_layers.iter().enumerate() {
                self.appearance(
                    &layer.appearance,
                    &format!("{path}.visual_layers[{layer_index}].appearance"),
                );
            }
            self.rect(
                &level.extraction.bounds,
                &format!("{path}.extraction.bounds"),
            );
            if !rect_in_rect(level.extraction.bounds, level.bounds) {
                self.error(
                    format!("{path}.extraction.bounds"),
                    "extraction must be inside level bounds",
                );
            }
            let mut interactive_ids = BTreeMap::new();
            let mut trigger_targets = Vec::new();
            for (interactive_index, interactive) in level.interactives.iter().enumerate() {
                let interactive_path = format!("{path}.interactives[{interactive_index}]");
                self.id(&interactive.id, &format!("{interactive_path}.id"));
                if interactive.id.0 == "extraction" {
                    self.error(format!("{interactive_path}.id"), "reserved id `extraction`");
                }
                if interactive_ids
                    .insert(&interactive.id, &interactive.kind)
                    .is_some()
                {
                    self.error(format!("{interactive_path}.id"), "duplicate interactive id");
                }
                self.rect(
                    &interactive.zone.bounds,
                    &format!("{interactive_path}.zone.bounds"),
                );
                match &interactive.kind {
                    super::InteractiveKind::Trigger { targets, .. } => {
                        for target in targets {
                            trigger_targets.push((target, interactive_path.clone()));
                        }
                    }
                    super::InteractiveKind::Pickup { artifact_id } => self.reference(
                        artifact_id,
                        &indexes.artifacts,
                        &format!("{interactive_path}.kind.artifact_id"),
                        "artifact",
                    ),
                    super::InteractiveKind::Checkpoint { spawn } => {
                        self.vec2(spawn, &format!("{interactive_path}.kind.spawn"));
                    }
                    super::InteractiveKind::BossZone { boss_id } => self.reference(
                        boss_id,
                        &indexes.enemies,
                        &format!("{interactive_path}.kind.boss_id"),
                        "enemy",
                    ),
                    super::InteractiveKind::Door { .. } => {}
                }
            }
            for (target, interactive_path) in trigger_targets {
                match interactive_ids.get(target) {
                    Some(super::InteractiveKind::Door { .. }) => {}
                    Some(_) => self.error(
                        format!("{interactive_path}.kind.targets"),
                        format!("target `{}` is not a door", target.0),
                    ),
                    None => self.error(
                        format!("{interactive_path}.kind.targets"),
                        format!("unknown interactive target `{}`", target.0),
                    ),
                }
            }
            for (geometry_index, polygon) in level.geometry.iter().enumerate() {
                if polygon.points.len() < 3 {
                    self.error(
                        format!("{path}.geometry[{geometry_index}].points"),
                        "expected at least 3 points",
                    );
                }
                for (point_index, point) in polygon.points.iter().enumerate() {
                    self.vec2(
                        point,
                        &format!("{path}.geometry[{geometry_index}].points[{point_index}]"),
                    );
                }
            }
            if level.spawns.is_empty() {
                self.error(
                    format!("{path}.spawns"),
                    "expected at least one enemy spawn",
                );
            }
            let mut archetypes = BTreeSet::new();
            for (spawn_index, spawn) in level.spawns.iter().enumerate() {
                let spawn_path = format!("{path}.spawns[{spawn_index}]");
                self.reference(
                    &spawn.enemy_id,
                    &indexes.enemies,
                    &format!("{spawn_path}.enemy_id"),
                    "enemy",
                );
                self.vec2(&spawn.position, &format!("{spawn_path}.position"));
                if !point_in_rect(spawn.position, level.bounds) {
                    self.error(
                        format!("{spawn_path}.position"),
                        "spawn must be inside level bounds",
                    );
                }
                if spawn.count == 0 {
                    self.error(format!("{spawn_path}.count"), "expected a positive value");
                }
                if spawn.count > 1 && spawn.interval_ticks == 0 {
                    self.error(
                        format!("{spawn_path}.interval_ticks"),
                        "expected a positive value for repeated spawns",
                    );
                }
                if let super::SpawnTrigger::EnterZone { zone } = &spawn.trigger {
                    self.rect(&zone.bounds, &format!("{spawn_path}.trigger.zone.bounds"));
                }
                archetypes.insert(&spawn.enemy_id);
                enemy_occurrences
                    .entry(&spawn.enemy_id)
                    .or_default()
                    .insert(index);
            }
            level_enemies.push(archetypes);
            for (reward_index, id) in level.rewards.iter().enumerate() {
                self.reference(
                    id,
                    &indexes.artifacts,
                    &format!("{path}.rewards[{reward_index}]"),
                    "artifact",
                );
            }
        }

        for order in 1..=bundle.levels.len() as u32 {
            if !orders.contains_key(&order) {
                self.error("levels", format!("missing campaign order {order}"));
            }
        }

        for (index, archetypes) in level_enemies.iter().enumerate() {
            let unique = archetypes
                .iter()
                .filter(|id| {
                    enemy_occurrences
                        .get(**id)
                        .is_some_and(|levels| levels.len() == 1)
                })
                .count();
            if unique * 5 < archetypes.len() * 3 {
                self.error(
                    format!("levels[{index}].spawns"),
                    format!(
                        "unique enemy archetypes {unique}/{}; at least 60% required, including bosses",
                        archetypes.len()
                    ),
                );
            }
        }
    }

    fn validate_music(&mut self, bundle: &ContentBundle) {
        for (index, score) in bundle.music.iter().enumerate() {
            let path = format!("music[{index}]");
            self.positive(score.tempo_bpm, &format!("{path}.tempo_bpm"));
            if score.instructions.is_empty() {
                self.error(
                    format!("{path}.instructions"),
                    "expected at least one instruction",
                );
            }
            let patches = self.index_ids(
                score.patches.iter().map(|patch| &patch.id),
                &format!("{path}.patches"),
            );
            for (patch_index, patch) in score.patches.iter().enumerate() {
                let patch_path = format!("{path}.patches[{patch_index}]");
                if patch.operators.len() != 4 {
                    self.error(
                        format!("{patch_path}.operators"),
                        format!("expected 4 FM operators, found {}", patch.operators.len()),
                    );
                }
                for (operator_index, operator) in patch.operators.iter().enumerate() {
                    let operator_path = format!("{patch_path}.operators[{operator_index}]");
                    self.non_negative(
                        operator.envelope.attack_seconds,
                        &format!("{operator_path}.envelope.attack_seconds"),
                    );
                    self.non_negative(
                        operator.envelope.decay_seconds,
                        &format!("{operator_path}.envelope.decay_seconds"),
                    );
                    self.unit_interval(
                        operator.envelope.sustain_level,
                        &format!("{operator_path}.envelope.sustain_level"),
                    );
                    self.non_negative(
                        operator.envelope.release_seconds,
                        &format!("{operator_path}.envelope.release_seconds"),
                    );
                    self.positive(
                        operator.frequency_ratio,
                        &format!("{operator_path}.frequency_ratio"),
                    );
                    self.finite(
                        operator.detune_cents,
                        &format!("{operator_path}.detune_cents"),
                    );
                    self.unit_interval(operator.level, &format!("{operator_path}.level"));
                }
                for (route_index, route) in patch.modulation.iter().enumerate() {
                    let route_path = format!("{patch_path}.modulation[{route_index}]");
                    if usize::from(route.source) >= patch.operators.len() {
                        self.error(format!("{route_path}.source"), "unknown FM operator index");
                    }
                    if usize::from(route.destination) >= patch.operators.len() {
                        self.error(
                            format!("{route_path}.destination"),
                            "unknown FM operator index",
                        );
                    }
                    self.non_negative(route.amount, &format!("{route_path}.amount"));
                }
            }

            let mut previous_tick = 0;
            let mut last_tick = 0;
            for (instruction_index, instruction) in score.instructions.iter().enumerate() {
                let instruction_path = format!("{path}.instructions[{instruction_index}]");
                if instruction_index > 0 && instruction.tick < previous_tick {
                    self.error(
                        format!("{instruction_path}.tick"),
                        "instructions must be ordered by tick",
                    );
                }
                previous_tick = instruction.tick;
                last_tick = instruction.tick;
                match &instruction.command {
                    MusicCommand::NoteOn {
                        patch_id,
                        frequency,
                        velocity,
                        ..
                    } => {
                        self.reference(
                            patch_id,
                            &patches,
                            &format!("{instruction_path}.command.patch_id"),
                            "FM patch",
                        );
                        self.positive(*frequency, &format!("{instruction_path}.command.frequency"));
                        self.unit_interval(
                            *velocity,
                            &format!("{instruction_path}.command.velocity"),
                        );
                    }
                    MusicCommand::NoteOff { .. } | MusicCommand::End => {}
                    MusicCommand::SetDelay {
                        delay_seconds,
                        feedback,
                        mix,
                    } => {
                        self.non_negative(
                            *delay_seconds,
                            &format!("{instruction_path}.command.delay_seconds"),
                        );
                        self.unit_interval(
                            *feedback,
                            &format!("{instruction_path}.command.feedback"),
                        );
                        self.unit_interval(*mix, &format!("{instruction_path}.command.mix"));
                    }
                    MusicCommand::SetReverb {
                        room_size,
                        damping,
                        mix,
                    } => {
                        self.unit_interval(
                            *room_size,
                            &format!("{instruction_path}.command.room_size"),
                        );
                        self.unit_interval(
                            *damping,
                            &format!("{instruction_path}.command.damping"),
                        );
                        self.unit_interval(*mix, &format!("{instruction_path}.command.mix"));
                    }
                    MusicCommand::SetDistortion { drive, mix } => {
                        self.non_negative(*drive, &format!("{instruction_path}.command.drive"));
                        self.unit_interval(*mix, &format!("{instruction_path}.command.mix"));
                    }
                }
            }
            if let Some(loop_ticks) = score.loop_ticks {
                if loop_ticks == 0 || loop_ticks <= last_tick {
                    self.error(
                        format!("{path}.loop_ticks"),
                        "expected a value greater than the last instruction tick",
                    );
                }
            }
        }
    }

    fn validate_localizations(&mut self, bundle: &ContentBundle) {
        let mut catalogs = BTreeMap::new();
        for (index, localization) in bundle.localizations.iter().enumerate() {
            let path = format!("localizations[{index}]");
            if localization.language.is_empty()
                || !localization
                    .language
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            {
                self.error(
                    format!("{path}.language"),
                    "expected a non-empty ASCII language tag",
                );
            }
            if catalogs
                .insert(localization.language.as_str(), index)
                .is_some()
            {
                self.error(format!("{path}.language"), "duplicate language catalog");
            }
            for (key, value) in &localization.entries {
                if key.is_empty() {
                    self.error(format!("{path}.entries"), "empty localization key");
                }
                if value.is_empty() {
                    self.error(format!("{path}.entries[{key}]"), "empty localized value");
                }
            }
        }
        if !catalogs.contains_key("en") {
            self.error("localizations", "missing required `en` catalog");
        }

        let mut required = Vec::new();
        for (index, operator) in bundle.operators.iter().enumerate() {
            self.text_keys(
                &format!("operators[{index}]"),
                [&operator.name, &operator.description],
                &mut required,
            );
            for (quote_index, quote) in operator.quotes.iter().enumerate() {
                self.text_keys(
                    &format!("operators[{index}].quotes[{quote_index}]"),
                    [quote],
                    &mut required,
                );
            }
        }
        for (index, weapon) in bundle.weapons.iter().enumerate() {
            self.text_keys(
                &format!("weapons[{index}]"),
                [&weapon.name, &weapon.description],
                &mut required,
            );
        }
        for (index, artifact) in bundle.artifacts.iter().enumerate() {
            self.text_keys(
                &format!("artifacts[{index}]"),
                [&artifact.name, &artifact.description],
                &mut required,
            );
        }
        for (index, enemy) in bundle.enemies.iter().enumerate() {
            self.text_keys(
                &format!("enemies[{index}].name"),
                [&enemy.name],
                &mut required,
            );
            for (attack_index, attack) in enemy.attacks.iter().enumerate() {
                self.text_keys(
                    &format!("enemies[{index}].attacks[{attack_index}].name"),
                    [&attack.name],
                    &mut required,
                );
            }
        }
        for (index, level) in bundle.levels.iter().enumerate() {
            self.text_keys(
                &format!("levels[{index}]"),
                [&level.title, &level.briefing.summary],
                &mut required,
            );
            for (intel_index, key) in level.briefing.intel.iter().enumerate() {
                self.text_keys(
                    &format!("levels[{index}].briefing.intel[{intel_index}]"),
                    [key],
                    &mut required,
                );
            }
        }

        for (language, catalog_index) in catalogs {
            let entries = &bundle.localizations[catalog_index].entries;
            for (source_path, key) in &required {
                if !entries.contains_key(*key) {
                    self.error(
                        format!("localizations[{catalog_index}].entries[{key}]"),
                        format!("missing key required by {source_path}; language `{language}`"),
                    );
                }
            }
        }
    }

    fn text_keys<'a>(
        &mut self,
        path: &str,
        keys: impl IntoIterator<Item = &'a TextKey>,
        required: &mut Vec<(String, &'a str)>,
    ) {
        for key in keys {
            if key.is_empty() {
                self.error(path, "empty localization key reference");
            }
            required.push((path.to_owned(), key));
        }
    }

    fn id(&mut self, id: &Id, path: &str) {
        let bytes = id.0.as_bytes();
        let valid = !bytes.is_empty()
            && bytes.len() <= 64
            && id.0.split('.').all(|segment| {
                let bytes = segment.as_bytes();
                !bytes.is_empty()
                    && bytes[0].is_ascii_lowercase()
                    && bytes.iter().all(|byte| {
                        byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'_'
                    })
                    && bytes.last() != Some(&b'_')
                    && !segment.contains("__")
            });
        if !valid {
            self.error(
                path,
                format!(
                    "invalid id `{}`; expected dot-separated lowercase snake_case ASCII segments, 1..=64 bytes",
                    id.0
                ),
            );
        }
    }

    fn reference(&mut self, id: &Id, indexed: &BTreeSet<&Id>, path: &str, kind: &str) {
        if !indexed.contains(id) {
            self.error(path, format!("unknown {kind} id `{}`", id.0));
        }
    }

    fn projectile(&mut self, projectile: &Projectile, path: &str) {
        self.positive(projectile.speed, &format!("{path}.speed"));
        self.positive(projectile.radius, &format!("{path}.radius"));
        if projectile.lifetime_ticks == 0 {
            self.error(
                format!("{path}.lifetime_ticks"),
                "expected a positive value",
            );
        }
        self.appearance(&projectile.appearance, &format!("{path}.appearance"));
    }

    fn appearance(&mut self, appearance: &VectorAppearance, path: &str) {
        if appearance.shapes.is_empty() {
            self.error(
                format!("{path}.shapes"),
                "expected at least one vector shape",
            );
        }
        for (index, shape) in appearance.shapes.iter().enumerate() {
            let shape_path = format!("{path}.shapes[{index}]");
            match shape {
                VectorShape::Circle {
                    center,
                    radius,
                    style,
                } => {
                    self.vec2(center, &format!("{shape_path}.center"));
                    self.positive(*radius, &format!("{shape_path}.radius"));
                    self.shape_style(style, &format!("{shape_path}.style"));
                }
                VectorShape::Rectangle {
                    center,
                    half_extents,
                    style,
                } => {
                    self.vec2(center, &format!("{shape_path}.center"));
                    self.positive(half_extents.x, &format!("{shape_path}.half_extents.x"));
                    self.positive(half_extents.y, &format!("{shape_path}.half_extents.y"));
                    self.shape_style(style, &format!("{shape_path}.style"));
                }
                VectorShape::Polygon { points, style } => {
                    if points.len() < 3 {
                        self.error(format!("{shape_path}.points"), "expected at least 3 points");
                    }
                    self.points(points, &shape_path);
                    self.shape_style(style, &format!("{shape_path}.style"));
                }
                VectorShape::Polyline { points, style } => {
                    if points.len() < 2 {
                        self.error(format!("{shape_path}.points"), "expected at least 2 points");
                    }
                    self.points(points, &shape_path);
                    self.shape_style(style, &format!("{shape_path}.style"));
                }
            }
        }
    }

    fn shape_style(&mut self, style: &ShapeStyle, path: &str) {
        if style.fill.is_none() && style.stroke.is_none() {
            self.error(path, "expected a fill or a stroke");
        }
        for (name, color) in [("fill", style.fill), ("stroke", style.stroke)] {
            if let Some(color) = color {
                for (index, component) in color.into_iter().enumerate() {
                    self.unit_interval(component, &format!("{path}.{name}[{index}]"));
                }
            }
        }
        self.non_negative(style.stroke_width, &format!("{path}.stroke_width"));
    }

    fn points(&mut self, points: &[Vec2], path: &str) {
        for (index, point) in points.iter().enumerate() {
            self.vec2(point, &format!("{path}.points[{index}]"));
        }
    }

    fn vec2(&mut self, value: &Vec2, path: &str) {
        self.finite(value.x, &format!("{path}.x"));
        self.finite(value.y, &format!("{path}.y"));
    }

    fn rect(&mut self, rect: &Rect, path: &str) {
        self.vec2(&rect.min, &format!("{path}.min"));
        self.vec2(&rect.max, &format!("{path}.max"));
        if rect.min.x >= rect.max.x || rect.min.y >= rect.max.y {
            self.error(path, "expected min.x < max.x and min.y < max.y");
        }
    }

    fn finite(&mut self, value: f32, path: &str) {
        if !value.is_finite() {
            self.error(path, "expected a finite number");
        }
    }

    fn non_negative(&mut self, value: f32, path: &str) {
        self.finite(value, path);
        if value < 0.0 {
            self.error(path, "expected a non-negative value");
        }
    }

    fn positive(&mut self, value: f32, path: &str) {
        self.finite(value, path);
        if value <= 0.0 {
            self.error(path, "expected a positive value");
        }
    }

    fn unit_interval(&mut self, value: f32, path: &str) {
        self.finite(value, path);
        if !(0.0..=1.0).contains(&value) {
            self.error(path, "expected a value from 0 to 1");
        }
    }

    fn error(&mut self, path: impl Into<String>, message: impl Into<String>) {
        self.errors.push(ContentError {
            path: path.into(),
            message: message.into(),
        });
    }
}

fn point_in_rect(point: Vec2, rect: Rect) -> bool {
    point.x >= rect.min.x && point.x <= rect.max.x && point.y >= rect.min.y && point.y <= rect.max.y
}

fn rect_in_rect(inner: Rect, outer: Rect) -> bool {
    point_in_rect(inner.min, outer) && point_in_rect(inner.max, outer)
}
