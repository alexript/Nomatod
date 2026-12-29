---
schema: 1
id: SUB-01MB1STQ6BW0GB7SXMFE4J6R95
kind: subtask
title: Реализовать swept-AABB ядро и твёрдую геометрию
priority: 10
parent: TSK-01MB1KRAXZ7BHBENKNJV55YYV0
result: 'Добавлен syringa_p::physics с Vec2, Aabb, ColliderId, SweepHit, Contact, MovementResult и CollisionWorld. Твёрдые формы/тайлы используют slab sweep с временем контакта и нормалью; move_body выполняет до 8 контактов, сохраняет tangent slide, сообщает truncated и не туннелирует. Hazard triggers собираются на фактически пройденных отрезках, включая высокоскоростные; solid перед hazard блокирует попадание. Добавлены 7 unit-тестов: high-speed wall, landing+slide, ceiling, corner, high-speed hazard, hazard за стеной, движение вдоль пола. Пройдены cargo fmt, Clippy -D warnings и cargo test --workspace (21 passed).'
created_at: 2026-12-29T21:03:19.7554681Z
updated_at: 2026-12-29T21:05:33.0504715Z
completed_at: 2026-12-29T21:05:33.0504715Z
reopened_at: null
deleted_at: null
---

В syringa-p добавить детерминированные Vec2/Aabb, твёрдые тайлы/формы и hazard triggers, swept-столкновения с временем контакта и итеративное разрешение скольжения без туннелирования. Покрыть тестами высокие скорости, стены/пол/потолок, углы и опасные зоны.

<!-- tasking-decompose:fingerprint=77dafb5f8a63b82f8c5f3292c6b1f9e1f0616c22f6022368535ec4c632f62a4e:index=0 -->
