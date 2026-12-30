---
schema: 1
id: SUB-01MB30JJBVAAR1KMYRMV5W4V9W
kind: subtask
title: Создать модель боевого HUD и обучения
priority: 20
parent: TSK-01MB1M1851XASNAZKF0MQ1FVF5
result: 'Добавлен HudPresenter/HudModel поверх VerticalSliceRoom: реальные HP, энергия и выбранное оружие, уведомления артефакта/чекпоинта, активный босс с current/max HP, контекстные подсказки, реплики оператора и keyboard/gamepad обучение с ограниченным сроком показа. VerticalSliceEvent теперь содержит CheckpointActivated; события обрабатываются один раз на tick/attempt. Три unit-теста проверяют данные, lifetime, boss и неизменность fixed-tick результатов при включённом обучении. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (227 тестов); cargo run -p nomatod -- --vertical-slice-smoke. Коммит 63aa205.'
created_at: 2026-12-30T08:20:27.1317529Z
updated_at: 2026-12-30T08:26:36.0964548Z
completed_at: 2026-12-30T08:26:36.0964548Z
reopened_at: null
deleted_at: null
---

Собирать HP, ресурс и выбранное оружие из VerticalSliceRoom/BrigadeInventory; события получения артефакта и чекпоинта, здоровье активного босса, контекстные подсказки и реплики оператора. Добавить неблокирующее обучение с keyboard/gamepad подсказками и ограниченным временем показа, не изменяя игровой ввод и fixed-tick результат. Покрыть unit-тестами.

<!-- tasking-decompose:fingerprint=df4fdada157078015cdc604bc3dd8df5b544e73403806a3be2019225d24afeac:index=0 -->
