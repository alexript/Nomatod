---
schema: 1
id: SUB-01MBADAV21HDTZZEB8QG55QMVJ
kind: subtask
title: Инвентаризировать параметры и добавить behavior схему
priority: 30
parent: TSK-01MB8NCQZS1GAMXZ7CH239VCKN
created_at: 2027-01-02T05:18:06.4019167Z
updated_at: 2027-01-02T05:18:06.4019167Z
completed_at: null
reopened_at: null
deleted_at: null
---

Часть TSK-01MB8NCQZS1GAMXZ7CH239VCKN. Зафиксировать в tasking inventory: что уже в JSON у enemies/weapons/artifacts/operators/enemy_behaviors и какие enemy параметры остаются Rust constants. Добавить EnemyBehavior/AI serde defaults для patrol_radius/gravity/max_fall_speed и detection/FOV/memory/telegraph/attack/recover/hurt/invulnerability; выбрать cooldown_ticks единственным источником recover_ticks без дублирования. Добавить strict validation диапазонов/FOV/ссылок с field paths и unit tests старого формата без behavior и нового. Не менять production behavior в этой части. Зелёные fmt/clippy/tests, коммит.

<!-- tasking-decompose:fingerprint=55b4541eaf6a48e87e8336b7748799ac6dfb7d0b809d0773cc2df5c96ab77277:index=0 -->
