---
schema: 1
id: TSK-01MB1KV808MQWYVY8FZQESSW0W
kind: task
title: Создать четырёх уникальных врагов уровня 4
priority: 30
parent: STO-01MB1KJW99M4BN5A4440KBDW3D
depends_on:
    - TSK-01MB1KNECBR8KAZD4EY85B1S6P
    - TSK-01MB1KV6C9P48JWCBHPP4131X1
result: 'Четыре уникальных врага уровня 4 реализованы через три подзадачи. Rammer делает rebound/shockwave, Climber прыгает и бьёт вниз, Catapult использует баллистику с коллизиями, Skater проходит one-way и оставляет мины. Векторные силуэты и комбинированные телеграфы читаемы. Data-driven спавны эксклюзивны уровню 4, сила согласована с артефактами 1–4. --biome4-enemies-smoke проверяет все сценарии и vector scenes; biome3, level-loader, enemy и vector smoke зелёные. fmt/clippy и 266 workspace-тестов пройдены. Коммиты: f23cb8b, eb8211a, b8cb9b0.'
created_at: 2026-12-29T19:18:45.5125689Z
updated_at: 2026-12-30T10:46:16.438327Z
completed_at: 2026-12-30T10:46:05.6804454Z
reopened_at: null
deleted_at: null
---

Добавить четыре новых архетипа четвёртого биома с более сложными комбинациями атак и взаимодействием с геометрией. Критерий: типы эксклюзивны уровню 4, телеграфы остаются читаемыми, сложность учитывает артефакты предыдущих уровней.
