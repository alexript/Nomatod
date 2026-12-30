---
schema: 1
id: TSK-01MB1KV7BHCPER0W7702ZX7QH9
kind: task
title: Создать четырёх уникальных врагов уровня 2
priority: 30
parent: STO-01MB1KJW99M4BN5A4440KBDW3D
depends_on:
    - TSK-01MB1KNECBR8KAZD4EY85B1S6P
    - TSK-01MB1KV6C9P48JWCBHPP4131X1
result: 'Четыре уникальных врага уровня 2 реализованы через три подзадачи. Charger, Mortar, Drifter и MineLayer отличаются от биома 1 механиками dash/triple area/phase shift/delayed mine, имеют векторные силуэты и телеграфы, HP/damage согласованы с артефактами 1–2. Data-driven спавны эксклюзивны уровню 2 и проверены validate_biome2_levels. --biome2-enemies-smoke подтверждает все механики и vector scenes; biome1, level-loader, enemy и vector smoke зелёные. fmt/clippy и 250 workspace-тестов пройдены. Коммиты: d5aeb64, 7c9483a, 65dd747.'
created_at: 2026-12-29T19:18:44.8496768Z
updated_at: 2026-12-30T09:55:52.4076912Z
completed_at: 2026-12-30T09:55:41.6276974Z
reopened_at: null
deleted_at: null
---

Добавить четыре новых архетипа второго биома с собственными силуэтами, поведением и атаками, рассчитанными на артефакты уровней 1–2. Критерий: типы не используются на других уровнях, механически отличаются от врагов уровня 1 и соответствуют единому стилю.
