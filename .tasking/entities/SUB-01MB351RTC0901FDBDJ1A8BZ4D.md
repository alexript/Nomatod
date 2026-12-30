---
schema: 1
id: SUB-01MB351RTC0901FDBDJ1A8BZ4D
kind: subtask
title: Интегрировать врагов уровня 2 и smoke
priority: 30
parent: TSK-01MB1KV7BHCPER0W7702ZX7QH9
depends_on:
    - SUB-01MB351RTC0901FDBDHT5Q7B0M
    - SUB-01MB351RTC0901FDBDHXQ8GSZP
result: 'Добавлены biome2_level.json и Biome2Encounter: Charger/Mortar/Drifter/MineLayer создаются только на уровне 2 по first_tick 0/90/180/270. validate_biome2_levels требует последовательность и запрещает типы на других уровнях. Добавлены локализации и --biome2-enemies-smoke: tutorial timeline, отклонение неверных кампаний, отсутствие общих ID с биомом 1, artifact power 1→2, рывок/3 области/фазовый сдвиг/отступление и одна мина на 15 damage, 2 vector scenes. Проверки: fmt/clippy, cargo test --workspace (250 тестов), --biome1-enemies-smoke и --level-loader-smoke. Коммит 65dd747.'
created_at: 2026-12-30T09:38:39.5640521Z
updated_at: 2026-12-30T09:55:41.6276974Z
completed_at: 2026-12-30T09:55:41.6276974Z
reopened_at: null
deleted_at: null
---

Добавить data-driven уровень/спавны только для биома 2 с эксклюзивностью типов, локализацией и бюджетом силы относительно артефактов 1–2. Добавить валидатор и --biome2-enemies-smoke: реальные спавны, рывок/залп/фазовый сдвиг/мины, отличия от биома 1 и vector scenes.

<!-- tasking-decompose:fingerprint=2a760ac9f76733f8d044d3a10b08df4ff966f52bd856d214d59a57961738e690:index=2 -->
