---
schema: 1
id: SUB-01MB364C40TVA9JJVGGKG4J3HE
kind: subtask
title: Интегрировать врагов уровня 3 и smoke
priority: 30
parent: TSK-01MB1KV7NT50PTAJFGXZHVJVCH
depends_on:
    - SUB-01MB364C40TVA9JJVGGDARE8FC
    - SUB-01MB364C40TVA9JJVGGG8C4NHK
result: 'Добавлены biome3_level.json и Biome3Encounter: Bulwark/Prism/Orbit/Spiker создаются только на уровне 3 по first_tick 0/90/180/270, с shaped_charge качества 3 и локализацией. validate_biome3_levels запрещает типы на других уровнях. --biome3-enemies-smoke проверяет timeline, отклонение неверных кампаний, отсутствие общих ID с биомом 2, artifact power 2→3, митигaцию без неуязвимости, орбиту и 4 области, последовательные шипы и 2 vector scenes. Проверки: fmt/clippy, cargo test --workspace (257 тестов), --biome2-enemies-smoke и --level-loader-smoke. Коммит 2febd3b.'
created_at: 2026-12-30T09:57:33.4401858Z
updated_at: 2026-12-30T10:18:36.0456911Z
completed_at: 2026-12-30T10:18:36.0456911Z
reopened_at: null
deleted_at: null
---

Добавить data-driven уровень 3 с эксклюзивными спавнами, локализацией и бюджетом силы относительно артефактов 1–3. Добавить валидатор и --biome3-enemies-smoke: митигaция без неуязвимости, орбита, радиальный залп, последовательные шипы, отсутствие типов на других уровнях и vector scenes.

<!-- tasking-decompose:fingerprint=aa3e191687c5b9cfe55edffb7ca834fc7a9c2757e9cff6da5a59c4fcf17906b9:index=2 -->
