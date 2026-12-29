---
schema: 1
id: SUB-01MB1NAH7M772YFGZNKSHRMDY2
kind: subtask
title: Реализовать семантический валидатор контента
priority: 10
parent: TSK-01MB1KNCHK3SCWG50R1XNNSJGF
depends_on:
    - SUB-01MB1NAH7M772YFGZNKNRQP5RQ
result: Добавлены ContentBundle::validate, ContentError и ValidationErrors с накоплением ошибок и точными путями. Реализованы проверки формата/уникальности Id, ссылок между всеми сущностями, шести ролей и возраста операторов, чисел и векторной геометрии, локализационных ключей для всех языков, последовательного campaign order, музыкальных патчей и инструкций. Для каждого уровня вычисляются архетипы, встречающиеся только на нём; требуется unique * 5 >= total * 3, боссы учитываются через общие spawns. Пройдены cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace и cargo run -p nomatod.
created_at: 2026-12-29T19:44:35.0606364Z
updated_at: 2026-12-29T19:51:59.3509868Z
completed_at: 2026-12-29T19:51:59.3509868Z
reopened_at: null
deleted_at: null
---

Проверять формат и уникальность идентификаторов, все ссылки, диапазоны чисел, возраст операторов, локализационные ключи, порядок кампании и долю уникальных архетипов врагов не менее 60% с учётом боссов. Возвращать ошибки с точными путями до запуска уровня.

<!-- tasking-decompose:fingerprint=607f97503373c9de55e1b244b2579271314b9cac44abbd91a9aa6afa27166053:index=1 -->
