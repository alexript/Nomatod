---
schema: 1
id: SUB-01MB1NAH7M772YFGZNKW97E10N
kind: subtask
title: Интегрировать загрузку и проверку контента в nomatod
priority: 10
parent: TSK-01MB1KNCHK3SCWG50R1XNNSJGF
depends_on:
    - SUB-01MB1NAH7M772YFGZNKSHRMDY2
result: 'Добавлены публичный ContentBundle::load_json и ContentLoadError для ошибок чтения, JSON и семантической валидации. В nomatod добавлен режим --validate-content <path>, выполняющий полную проверку до обычного запуска; неверные аргументы возвращают код 2, ошибочный контент — 1. Формат Id уточнён как dot-separated lowercase snake_case segments. Проверки пройдены: cargo fmt, Clippy -D warnings, cargo test --workspace, обычный cargo run. Реальный полный bundle успешно загружен (6 operators, 1 levels, 2 enemies); копия с enemy.missing отклонена с кодом 1 и ошибкой levels[0].spawns[0].enemy_id: unknown enemy id `enemy.missing`. Временные JSON удалены.'
created_at: 2026-12-29T19:44:35.0606364Z
updated_at: 2026-12-29T19:57:07.0740577Z
completed_at: 2026-12-29T19:57:07.0740577Z
reopened_at: null
deleted_at: null
---

Добавить публичную загрузку ContentBundle из JSON и режим командной строки для проверки файла контента до запуска игрового цикла. Проверить реальные сценарии успешной загрузки и отклонения ошибочных ссылок.

<!-- tasking-decompose:fingerprint=607f97503373c9de55e1b244b2579271314b9cac44abbd91a9aa6afa27166053:index=2 -->
