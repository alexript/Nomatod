---
schema: 1
id: SUB-01MB2983SEYP110GX5XQW7HTKA
kind: subtask
title: Собрать данные и симуляцию комнаты вертикального среза
priority: 10
parent: TSK-01MB1KRBSS9K6BVANS1JDZB2A1
result: 'Создана data-driven комната `content/vertical_slice.json` (24 м: пол, барьер, one-way платформа, Skitter, pickup стабилизатора, checkpoint, эвакуация) и `VerticalSliceRoom` в `src/vertical_slice.rs`. Fixed-tick runtime напрямую объединяет `CompiledLevel`, `OperatorMovement`, `BrigadeInventory`, `WorldInteractions`, `EnemyActor`, `CombatWorld` и `LevelSession`; игрок реально стреляет, получает/наносит урон, подбирает и сразу экипирует артефакт, умирает, перезапускает попытку с исходным врагом/арсеналом и эвакуируется. Модульные тесты подтверждают движение, выстрел, pickup/equip, evacuation и retry. Добавлена английская локализация комнаты. Пройдены fmt, Clippy `-D warnings` и `cargo test --workspace` (206 тестов). Коммит: `91cd7ce feat: assemble vertical slice room runtime`.'
created_at: 2026-12-30T01:32:47.2785271Z
updated_at: 2026-12-30T01:38:49.3605556Z
completed_at: 2026-12-30T01:38:49.3605556Z
reopened_at: null
deleted_at: null
---

Создать небольшую проходимую data-driven комнату и связать существующие ввод, движение, коллизии, бой, общего врага, артефакт, урон, смерть/respawn и эвакуацию в единый runtime. Комната не должна дублировать правила этих систем.

Визуальная норма: `DOC-01MB1TTCTZ8JMP3TX20P23GRKE`, разделы 4 (палитра), 5 (векторные примитивы), 9 (Relay Outpost), 10 (telegraphs), 12 (fixed-tick анимация).

<!-- tasking-decompose:fingerprint=d7a9a9e4a328f548e322a4436b8bc1f0faec1eda711b3e1ed3e5536dd95eb9c2:index=0 -->
