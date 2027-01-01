---
schema: 1
id: STO-01MB8NBS3GV92GKXPM3NSQBTRY
kind: story
title: 16. Редактор игровых сущностей и поведения (nomatod-entity-editor)
priority: 30
parent: EPI-01MB1KHP2WHB7RNRQPH1KJ1DK7
created_at: 2027-01-01T12:59:56.9126086Z
updated_at: 2027-01-01T12:59:56.9126086Z
completed_at: null
reopened_at: null
deleted_at: null
---

Требование: среди вспомогательных редакторов проекта (audio-editor — готов, visual-editor — story 04 визуального эпика, level-editor — story эпика больших уровней) отсутствует редактор игровых сущностей: монстров/боссов, оружия, артефактов, операторов. Главное требование пользователя: возможность редактировать ПОВЕДЕНИЕ и параметры поведения сущностей, обладающих поведением.

Текущее состояние данных (инвентаризация, 2027-01-01):
- Враги — JSON-ресурсы: `crates/nomatod/content/{common,biome1..5}_enemies.json`, боссы `boss_relay_warden.json`/`boss_forge_colossus.json`: id, boss, health, movement{kind: ground|flying|stationary, speed, acceleration, jump_speed}, attacks[{damage{amount,kind}, cooldown_ticks, range, projectile{speed, radius, lifetime_ticks, piercing, appearance}}], appearance, drops.
- Каталог привязок `content/enemy_behaviors.json`: enemy_id→behavior_id, exclusive_to, min/max_multiplier, resistances.
- РАЗРЫВ: параметры поведения, живущие в Rust, а не в данных — `AiParameters` (enemy_ai.rs: detection_range, field_of_view_degrees, memory_ticks, telegraph_ticks, attack_ticks, recover_ticks, hurt_ticks, invulnerability_ticks — все в hardcoded Default) и `EnemyBehavior` (enemy_actor.rs: patrol_radius, gravity, max_fall_speed; часть полей выводится из behavior.attack в EnemyActor::new). Состояния AI: Idle/Pursue/Telegraph/Attack/Recover/Hurt/Dead.
- Оружие и артефакты — `content/artifacts.json`: weapons[] (damage, fire_mode, cooldown_ticks, energy_per_shot, projectile), artifacts[] (эффекты, совместимость, редкость); реестр content::ResourceRegistry поддерживает typed operator/weapon/artifact/enemy/level.

Целевое решение: standalone-пакет `crates/nomatod-entity-editor` (бинарник `nomatod-entity-editor`) по образцу nomatod-level-editor: зависимость от `nomatod` (схемы + симуляция) и `syringa-p`, векторный UI (Scene/VectorFont), полная навигация с клавиатуры и геймпада (мышь опциональна), lenient-открытие, независимые drafts, undo/redo, revert, атомарное сохранение, строгая валидация, headless/оконный smoke. Ключевая capability — песочница поведения: реальный fixed-tick прогон отредактированной сущности против оператора/мишени с временной шкалой состояний AI и сравнением до/после.

Задачи истории: 1) вынос параметров поведения в ресурсы (закрытие разрыва); 2) каркас редактора; 3) панели параметров всех типов сущностей; 4) песочница поведения; 5) приёмка и документация. Готово, когда поведение любой сущности правится данными в редакторе, проверяется прогоном симуляции и сохраняется атомарно, а стандартные проверки workspace зелёные.
