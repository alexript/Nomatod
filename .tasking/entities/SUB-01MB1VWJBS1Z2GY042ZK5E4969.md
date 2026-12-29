---
schema: 1
id: SUB-01MB1VWJBS1Z2GY042ZK5E4969
kind: subtask
title: Реализовать общий расчёт урона и события попадания
priority: 10
parent: TSK-01MB1KRCCP7A135AF2ZBV8W0NF
result: 'Добавлен nomatod::combat::damage с EntityId, Team, DamageSource, DamagePacket, DamageTarget, DamageResistances, HitEvent и DamageRejection. calculate_hit проверяет self/friendly permissions, finite positive значения, specialization и resistance, детерминированно округляет итог и ограничивает u32; малый положительный hit даёт минимум 1. HitEvent::apply использует Health и invulnerability. Все DamageType проходят один общий путь. Добавлены 5 unit-тестов: пять специализаций с resistance/rounding, self/friendly opt-in, invalid/zero damage, small hit, Health integration. Пройдены cargo fmt, Clippy -D warnings и cargo test --workspace (53 passed).'
created_at: 2026-12-29T21:39:17.4976495Z
updated_at: 2026-12-29T21:41:02.040833Z
completed_at: 2026-12-29T21:41:02.040833Z
reopened_at: null
deleted_at: null
---

Добавить EntityId/Team, DamagePacket, сопротивления по DamageType, модификаторы специализации, детерминированный расчёт и HitEvent с источником/владельцем. Исключить friendly fire и self-hit по умолчанию с явными опциями. Покрыть тестами все специализации и граничные случаи.

<!-- tasking-decompose:fingerprint=60577b08bb7911cb4d2b6c673717799a044ccf43f675f6880a0287e5a57e7a94:index=0 -->
