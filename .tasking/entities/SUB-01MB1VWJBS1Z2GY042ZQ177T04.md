---
schema: 1
id: SUB-01MB1VWJBS1Z2GY042ZQ177T04
kind: subtask
title: Реализовать снаряды, melee и областные попадания
priority: 10
parent: TSK-01MB1KRCCP7A135AF2ZBV8W0NF
depends_on:
    - SUB-01MB1VWJBS1Z2GY042ZNHJ0YDM
result: 'Добавлены CombatWorld, CombatTarget, Projectile, MeleeAttack и AreaAttack. Swept projectiles сортируют контакты по времени/EntityId, учитывают wall_time, owner/friendly rules, piercing и lifetime ticks; HitEvent создаётся через общий calculate_hit. Melee hurtbox и radial area с AABB distance хранят hit_targets и не дублируют урон. Добавлены 7 интеграционных тестов: high-speed owner/friendly skip, wall block, piercing stable order/no repeats, melee duration, area radius/team, lifetime, все DamageType в projectile. Уточнено, что piercing=2 позволяет два дополнительных прохождения после первой цели. Пройдены fmt, Clippy -D warnings и cargo test --workspace (66 passed).'
created_at: 2026-12-29T21:39:17.4976495Z
updated_at: 2026-12-29T21:48:01.9207185Z
completed_at: 2026-12-29T21:48:01.9207185Z
reopened_at: null
deleted_at: null
---

Добавить CombatWorld с swept projectiles, piercing/lifetime, melee hurtboxes и radial area damage на fixed ticks. Проверять столкновения с геометрией и владельцем, команды и отсутствие повторных попаданий, выдавать HitEvent. Добавить интеграционные тесты всех специализаций.

<!-- tasking-decompose:fingerprint=60577b08bb7911cb4d2b6c673717799a044ccf43f675f6880a0287e5a57e7a94:index=2 -->
