---
schema: 1
id: TSK-01MB1KRAN58FXC5R8BTNWRMA3Q
kind: task
title: Реализовать движение и прыжки оператора
priority: 10
parent: STO-01MB1KJVRZKP83EVAAPV3JXMXZ
depends_on:
    - TSK-01MB1KRAC7C1Q18NKR7NXJF71P
    - TSK-01MB1KRAXZ7BHBENKNJV55YYV0
result: 'Добавлен nomatod::movement с MovementParameters, MovementInput и OperatorMovement поверх KinematicCharacter. Реализованы run acceleration/deceleration, air control, gravity/fall gravity/max fall, variable jump cut, coyote ticks, jump buffer ticks и drop-through. MovementParameters::from_profile использует параметры оператора. Все счётчики целочисленные, step принимает fixed_dt и повторяем. Добавлены 6 unit-тестов: разгон до run_speed и торможение, низкий/высокий прыжок, прыжок после потери опоры, buffered jump при посадке, повторяемость 120 тиков и отличия MovementProfile. Пройдены cargo fmt, Clippy -D warnings и cargo test --workspace (38 passed).'
created_at: 2026-12-29T19:17:09.9250508Z
updated_at: 2026-12-29T21:12:05.9158913Z
completed_at: 2026-12-29T21:12:05.9158913Z
reopened_at: null
deleted_at: null
---

Настроить бег, ускорение/торможение, переменную высоту прыжка, падение, coyote time и jump buffering в духе Mega Man; параметры должны допускать различия операторов. Критерий: управление отзывчиво при разном FPS, поведение повторяемо на fixed timestep, основные переходы покрыты тестами.
