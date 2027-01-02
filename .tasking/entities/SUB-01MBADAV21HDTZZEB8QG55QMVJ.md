---
schema: 1
id: SUB-01MBADAV21HDTZZEB8QG55QMVJ
kind: subtask
title: Инвентаризировать параметры и добавить behavior схему
priority: 30
parent: TSK-01MB8NCQZS1GAMXZ7CH239VCKN
result: 'Инвентаризация сохранена в DOC-01MBAE39HM5ATYE9XQS1W0KHZ5: полные схемы weapons/artifacts/operators/enemy_behaviors и прежние Rust-only enemy/AI constants. Enemy получил behavior + behavior.ai с serde defaults для старого JSON; recover/range/damage не дублируются и остаются в attack. ContentBundle validation покрывает finite/ranges, FOV 0–360, positive timings и точные paths. Добавлены old-format/default и new-format roundtrip tests, а также field-path regression. Обновлены два Rust fixtures. Зелёные content tests, fmt, clippy -D warnings и полный cargo test --workspace --test-threads=1 (после устранения orphan nomatod.exe lock). Commit aa439ba.'
created_at: 2027-01-02T05:18:06.4019167Z
updated_at: 2027-01-02T05:44:03.9739368Z
completed_at: 2027-01-02T05:44:03.9739368Z
reopened_at: null
deleted_at: null
---

Часть TSK-01MB8NCQZS1GAMXZ7CH239VCKN. Зафиксировать в tasking inventory: что уже в JSON у enemies/weapons/artifacts/operators/enemy_behaviors и какие enemy параметры остаются Rust constants. Добавить EnemyBehavior/AI serde defaults для patrol_radius/gravity/max_fall_speed и detection/FOV/memory/telegraph/attack/recover/hurt/invulnerability; выбрать cooldown_ticks единственным источником recover_ticks без дублирования. Добавить strict validation диапазонов/FOV/ссылок с field paths и unit tests старого формата без behavior и нового. Не менять production behavior в этой части. Зелёные fmt/clippy/tests, коммит.

<!-- tasking-decompose:fingerprint=55b4541eaf6a48e87e8336b7748799ac6dfb7d0b809d0773cc2df5c96ab77277:index=0 -->
