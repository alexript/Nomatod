---
schema: 1
id: TSK-01MB1KRCCP7A135AF2ZBV8W0NF
kind: task
title: Реализовать общую систему оружия и урона
priority: 10
parent: STO-01MB1KJVXK60HGAN2AF535ZNW4
depends_on:
    - TSK-01MB1KNCHK3SCWG50R1XNNSJGF
    - TSK-01MB1KRAN58FXC5R8BTNWRMA3Q
result: 'Общая система оружия и урона реализована тремя подзадачами. Коммиты: 0f02d78 (DamagePacket/Team/resistances/HitEvent), a7b9f95 (WeaponRuntime cooldown/semi/auto/burst/charge/energy), 113afc1 (CombatWorld swept projectiles/piercing/lifetime/melee/area). Все специализации используют один расчёт; self/friendly и стены обрабатываются корректно; события не дублируются; cooldown и попадания определяются fixed ticks, а не FPS. Добавлены 18 новых тестов; все 66 unit-тестов workspace, Clippy и форматирование прошли.'
created_at: 2026-12-29T19:17:11.7025932Z
updated_at: 2026-12-29T21:48:17.6499777Z
completed_at: 2026-12-29T21:48:01.9207185Z
reopened_at: null
deleted_at: null
---

Добавить атаки, снаряды, ближние и областные попадания, скорострельность/заряд/энергию, типы урона, сопротивления, команду источника и события попадания. Критерий: все специализации используют общие проверенные правила, урон не зависит от FPS, столкновения атак и владельцев корректны.
