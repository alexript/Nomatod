---
schema: 1
id: TSK-01MB1KV6PESRSW1CY9GJH2GBTZ
kind: task
title: Создать два общих типа врагов
priority: 20
parent: STO-01MB1KJW99M4BN5A4440KBDW3D
depends_on:
    - TSK-01MB1KNECBR8KAZD4EY85B1S6P
    - TSK-01MB1KV6C9P48JWCBHPP4131X1
result: 'Реализованы два общих архетипа по `DOC-01MB1TTCTZ8JMP3TX20P23GRKE`: наземный Skitter с клиновидным корпусом, тремя опорами и melee-атакой, летающий Needlewing с отдельными крыльями и электрическим заострённым снарядом. Добавлены `content/common_enemies.json`, валидируемый `CommonEnemyCatalog` и spawn через существующие fixed-tick AI/физику; добавлены английские строки. `--common-enemies-smoke` реально прогоняет обоих врагов в Relay Outpost и Flooded Foundry, проверяет telegraphs, векторную тесселяцию, 12 атак и 12 попаданий; композиция двух уровней с двумя общими и четырьмя уникальными типами даёт 4/6 = 66,7% уникальных. Пройдены fmt, Clippy `-D warnings`, `cargo test --workspace` (204 теста) и smoke. Коммит: `bce5c6f feat: add reusable Skitter and Needlewing enemies`.'
created_at: 2026-12-29T19:18:44.1743362Z
updated_at: 2026-12-30T01:32:07.3973147Z
completed_at: 2026-12-30T01:32:07.3973147Z
reopened_at: null
deleted_at: null
---

Реализовать два переиспользуемых архетипа с понятными различиями и векторным исполнением по своду стиля, которые могут составлять не более двух обычных типов на уровне. Критерий: враги работают в разных биомах без изменения кода, а их повторное использование не мешает достичь 60% уникальных типов.

Визуальная норма: `DOC-01MB1TTCTZ8JMP3TX20P23GRKE`, разделы 3 (силуэт), 4 (палитра), 5 (Skitter и векторные примитивы), 9 (биомы), 10 (telegraphs), 12 (fixed-tick анимация), 13 (контроль интеграции).
