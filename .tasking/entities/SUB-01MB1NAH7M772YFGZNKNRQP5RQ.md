---
schema: 1
id: SUB-01MB1NAH7M772YFGZNKNRQP5RQ
kind: subtask
title: Определить Rust-схемы игрового контента
priority: 10
parent: TSK-01MB1KNCHK3SCWG50R1XNNSJGF
result: Добавлена библиотека nomatod с модулем content и единым JSON ContentBundle. Определены serde-схемы стабильных Id, операторов, оружия, артефактов и модификаторов, совместимости, врагов и боссов, векторного представления, уровней и разведданных, локализаций, FM-патчей и музыкальных инструкций с delay/reverb/distortion. Неизвестные поля отклоняются; уровни хранятся в Vec без ограничения пятью. Добавлен ContentBundle::from_json_str. Зафиксированы serde 1.0 и serde_json 1.0 в Cargo.lock. Пройдены cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace и cargo run -p nomatod.
created_at: 2026-12-29T19:44:35.0606364Z
updated_at: 2026-12-29T19:48:19.9570429Z
completed_at: 2026-12-29T19:48:19.9570429Z
reopened_at: null
deleted_at: null
---

Добавить serde-схемы стабильных идентификаторов, операторов, оружия, артефактов, совместимости, врагов, уровней, локализации и музыкальных FM-инструкций. Выбрать единый JSON-формат и обеспечить десериализацию полного ContentBundle без игровых ограничений на пять уровней.

<!-- tasking-decompose:fingerprint=607f97503373c9de55e1b244b2579271314b9cac44abbd91a9aa6afa27166053:index=0 -->
