---
schema: 1
id: SUB-01MB30JJBVAAR1KMYRMX446TPJ
kind: subtask
title: Добавить vector HUD и hud smoke
priority: 20
parent: TSK-01MB1M1851XASNAZKF0MQ1FVF5
depends_on:
    - SUB-01MB30JJBVAAR1KMYRMV5W4V9W
    - SUB-01MB30JJBVAAR1KMYRMVZR7X16
result: 'Добавлены hud_visual и --hud-smoke. Векторные HP/energy bars, оружие, уведомления артефакта/чекпоинта, boss HP, контекстные подсказки, реплики, неблокирующее обучение и экраны смерти/эвакуации/финала с предметами и focused retry/continue. Smoke использует реальные VerticalSliceRoom события и keyboard/gamepad ввод: движение/огонь, pickup/checkpoint/boss, death retry, evacuation continue и final return; предметы соответствуют попытке, 14 сцен тесселлированы в двух разрешениях. Проверки: cargo run -p nomatod -- --hud-smoke; fmt/clippy; cargo test --workspace (230 тестов). Коммит 2e5c866.'
created_at: 2026-12-30T08:20:27.1317529Z
updated_at: 2026-12-30T08:41:38.5637626Z
completed_at: 2026-12-30T08:41:38.5637626Z
reopened_at: null
deleted_at: null
---

Отрисовать HUD, обучение, босса, подсказки/реплики и экраны смерти/эвакуации/финала векторными панелями, индикаторами и текстом. Добавить --hud-smoke: реальные игровые события и состояния, читаемость в двух разрешениях, обучение без блокировки ввода, keyboard/gamepad retry/continue, соответствие результатов попытке и тесселляция всех сцен.

<!-- tasking-decompose:fingerprint=df4fdada157078015cdc604bc3dd8df5b544e73403806a3be2019225d24afeac:index=2 -->
