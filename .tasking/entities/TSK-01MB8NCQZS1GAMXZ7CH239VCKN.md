---
schema: 1
id: TSK-01MB8NCQZS1GAMXZ7CH239VCKN
kind: task
title: Вынести параметры поведения сущностей в ресурсы
priority: 30
parent: STO-01MB8NBS3GV92GKXPM3NSQBTRY
result: 'Задача завершена через три подзадачи. aa439ba: inventory, Enemy behavior/AI serde schema, strict validation и old/new format tests. 5c4e23c: общий EnemyActor::from_resource, миграция всех 24 common/biome/boss resources и удаление Rust telegraph/spawn constants. Финальная проверка: grep-аудит чист для production, vertical-slice baseline/after идентичен (964 ticks), regression 33 сценария и 105 строк совпадают после исключения только недетерминированных performance lines. Доказательства и инвентаризация сохранены в DOC-01MBAE39HM5ATYE9XQS1W0KHZ5 и target/verification/enemy-behavior-regression-comparison.json. fmt, clippy -D warnings, полный workspace test --test-threads=1 зелёные.'
created_at: 2027-01-01T13:00:28.5377165Z
updated_at: 2027-01-02T06:33:06.3038799Z
completed_at: 2027-01-02T06:32:51.0519512Z
reopened_at: null
deleted_at: null
---

Первая задача истории STO-01MB8NBS3GV92GKXPM3NSQBTRY (редактор сущностей). Без этого шага редактору нечего редактировать: главные параметры поведения врагов сейчас захардкожены в Rust, а не в ресурсах.

Требования:
1. Инвентаризация всех типов сущностей с поведением и их параметров: враги/боссы (movement, attacks, AI), оружие (fire_mode, cooldown_ticks, energy_per_shot, projectile), артефакты (эффекты, совместимость, сила), операторы (статы, специализации), привязки `enemy_behaviors.json` (multiplier, resistances, exclusive_to). Зафиксировать в задаче список: что уже в JSON, что в Rust-константах.
2. Вынести в схему enemy-ресурса секцию поведения с serde-дефолтами (обратная совместимость чтения старых файлов): `behavior: { patrol_radius, gravity, max_fall_speed, ai: { detection_range, field_of_view_degrees, memory_ticks, telegraph_ticks, attack_ticks, recover_ticks (уже есть в attacks.cooldown_ticks — разрешить дублирование или ссылке, выбрать одно), hurt_ticks, invulnerability_ticks } }`. `EnemyActor::new` и `enemy_ai` должны получать ВСЕ параметры только из ресурса (Default остаётся лишь как значение serde-дефолтов и для тестов); убрать скрытые константы поведения из `EnemyActor::new`.
3. Валидация схемы: диапазоны (positive speeds, ticks, fov 0–360 и т.п.), ссылки damage kind, корректные сообщения с путём поля. Расширить строгий реестр/валидаторы контента.
4. Миграция контента: всем существующим врагам/боссам (`common_enemies.json`, `biome1..5_enemies.json`, оба босса) записать текущие фактические значения (serde-дефолты AiParameters и текущие patrol/gravity/fall из enemy_actor.rs) — игровое поведение НЕ должно измениться ни на тик.
5. Доказательство неизменности: прогон существующих headless smoke (vertical-slice, regression) до/после с идентичным результатом симуляции; юнит-тесты десериализации старого (без секции) и нового формата.

Критерии готовности:
- Ни одного параметра поведения врагов вне JSON (grep-аудит констант AiParameters/EnemyBehavior в коде игры, кроме serde-дефолтов).
- Все проверки `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` зелёные; regression-smoke идентичен до/после.
- Коммит(ы) с хешами в result.
