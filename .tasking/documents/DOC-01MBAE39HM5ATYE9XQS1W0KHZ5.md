---
schema: 1
id: DOC-01MBAE39HM5ATYE9XQS1W0KHZ5
title: Entity behavior — инвентаризация ресурсов и Rust constants
entity_id: TSK-01MB8NCQZS1GAMXZ7CH239VCKN
created_at: 2027-01-02T05:31:27.6681356Z
updated_at: 2027-01-02T05:31:27.6681356Z
deleted_at: null
---

# Entity behavior: инвентаризация

Связано с `SUB-01MBADAV21HDTZZEB8QG55QMVJ`.

| Сущность | Уже в JSON | Оставшиеся Rust constants / решение |
|---|---|---|
| Enemies и bosses | `id`, `name`, `boss`, `health`; `movement.kind/speed/acceleration/jump_speed`; `attacks[].name/damage/cooldown_ticks/range/projectile`; `appearance`, `drops` | `patrol_radius`, `gravity`, `max_fall_speed` задавались в spawn modules. AI detection/FOV/memory/telegraph/attack/hurt/invulnerability сочетали module overrides и `AiParameters::default`. Теперь схема имеет `behavior` + `behavior.ai`; `attack.range`, `cooldown_ticks`, damage остаются единственными источниками attack range/recovery/damage |
| Weapons | `damage`, `fire_mode`, `cooldown_ticks`, `energy_per_shot`, полный `projectile` | Схема уже полная; миграция не требуется |
| Artifacts | `quality`, `effect`: weapon reference либо modifiers со `stat`, `operation`, `value`; compatibility отдельно содержит `operator_id`, `artifact_id`, `efficiency` | Схема уже полная; миграция не требуется |
| Operators | `age`, `role`, `quotes`, `movement.run_speed/ground_acceleration/air_control/jump_speed/gait`, `damage_specialization`, `starting_artifacts`, `appearance` | Схема уже полная; миграция не требуется |
| `enemy_behaviors.json` | `enemy_id`, `behavior_id`, `exclusive_to`, `min_multiplier`, `max_multiplier`, `resistances[].kind/multiplier` | Уже версионированный ресурс с диапазонами и exclusive/unique validation; не дублирует новую `Enemy.behavior` |

Новые `EnemyBehavior`/`EnemyAiBehavior` используют serde defaults: patrol 2.0, gravity 35.0, max fall 20.0; AI 12.0 detection, 140° FOV, memory 90, telegraph 18, attack 3, hurt 8, invulnerability 4. Старые JSON без `behavior` читаются. `ContentBundle::validate` проверяет finite/ranges, FOV 0–360 и positive timing fields с точными paths. Runtime migration и запись фактических per-archetype overrides выполняются следующей зависимой подзадачей.
