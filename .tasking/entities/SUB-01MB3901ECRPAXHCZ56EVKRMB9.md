---
schema: 1
id: SUB-01MB3901ECRPAXHCZ56EVKRMB9
kind: subtask
title: Интегрировать врагов уровня 5 и smoke
priority: 30
parent: TSK-01MB1KV8CPEVFMKR7E4E7T4B8P
depends_on:
    - SUB-01MB3901ECRPAXHCZ56ABH5EX0
    - SUB-01MB3901ECRPAXHCZ56BNMH56M
result: 'Добавлены biome5_level.json и Biome5Encounter: Aegis/Nullifier/Overlord/Harbinger эксклюзивны уровню 5 и создаются по first_tick 0/90/180/270, с field_kit качества 5 и локализацией. validate_biome5_levels запрещает типы на других уровнях. --biome5-enemies-smoke проверяет timeline, отклонение неверных кампаний, отсутствие общих ID с биомом 4, artifact power 4→5, уязвимости специализаций, фазовый сдвиг, смену атак Overlord, уязвимое окно Harbinger и 2 vector scenes. Проверки: fmt/clippy, cargo test --workspace (273 теста), --biome4-enemies-smoke и --level-loader-smoke. Коммит 87382f5.'
created_at: 2026-12-30T10:47:37.1648982Z
updated_at: 2026-12-30T11:13:49.669131Z
completed_at: 2026-12-30T11:13:49.669131Z
reopened_at: null
deleted_at: null
---

Добавить data-driven уровень 5 с эксклюзивными спавнами, локализацией и бюджетом силы финальной экипировки. Добавить валидатор и --biome5-enemies-smoke: уязвимости разных сборок, фазовый сдвиг, смена атак Overlord, радиальный залп и уязвимое окно Harbinger, vector scenes.

<!-- tasking-decompose:fingerprint=1083b71e5ef1f8424ffdd7b4ddf8b33bc436f5ce7a85cc613114f4c26e27d153:index=2 -->
