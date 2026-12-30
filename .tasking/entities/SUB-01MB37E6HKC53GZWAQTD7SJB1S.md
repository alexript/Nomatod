---
schema: 1
id: SUB-01MB37E6HKC53GZWAQTD7SJB1S
kind: subtask
title: Интегрировать врагов уровня 4 и smoke
priority: 30
parent: TSK-01MB1KV808MQWYVY8FZQESSW0W
depends_on:
    - SUB-01MB37E6HKC53GZWAQT6SYWHFB
    - SUB-01MB37E6HKC53GZWAQT9JT63E2
result: 'Добавлены biome4_level.json и Biome4Encounter: Rammer/Climber/Catapult/Skater эксклюзивны уровню 4 и создаются по first_tick 0/90/180/270. Уровень содержит wall, one-way и ballistic geometry, arc_welder качества 4 и локализацию. validate_biome4_levels запрещает типы на других уровнях. --biome4-enemies-smoke проверяет timeline, отклонение неверных кампаний, отсутствие общих ID с биомом 3, artifact power 3→4, wall rebound/shockwave, вертикальное попадание, детонацию снаряда, drop-through/мину и 2 vector scenes. Проверки: fmt/clippy, cargo test --workspace (266 тестов), --biome3-enemies-smoke и --level-loader-smoke. Коммит b8cb9b0.'
created_at: 2026-12-30T10:20:23.9878941Z
updated_at: 2026-12-30T10:46:05.6804454Z
completed_at: 2026-12-30T10:46:05.6804454Z
reopened_at: null
deleted_at: null
---

Добавить data-driven уровень 4 с эксклюзивными спавнами, геометрией для wall/drop-through/ballistic сценариев, локализацией и бюджетом силы относительно артефактов 1–4. Добавить валидатор и --biome4-enemies-smoke: отскок, вертикальный снаряд, баллистика, drop-through, мины и vector scenes.

<!-- tasking-decompose:fingerprint=f3d918214d228cbc2286495ace10621e68f67e7757a19d5bb1a3e567a28bb618:index=2 -->
