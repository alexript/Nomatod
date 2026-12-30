---
schema: 1
id: SUB-01MB269ZSK9GV6AP70QHVZXP3A
kind: subtask
title: Реализовать баллистику и взрывы Tessa
priority: 20
parent: TSK-01MB1KRD9AYM3C91KT9Y893TKQ
result: Добавлена баллистика Tessa, коммит e103df9. TessaProfile соответствует HP125/run6.5/accel45/air0.45/jump11.8/Heavy. BombardierCombat заряжает mortar 0–45 ticks, рассчитывает velocity/gravity/fuse, перемещает shell через CollisionWorld.move_body и детонирует при contacts/истечении fuse в CombatWorld.spawn_area. Есть ammo6, fire cooldown24, cluster special (3 shells/ammo2/cooldown45), radius2.8 и anti-armor Explosive multiplier1.35. Четыре теста проверяют профиль, charge/ammo/cooldown, floor AoE по группе и стену перед дальней целью. Все стандартные проверки и 188 тестов прошли.
created_at: 2026-12-30T00:41:22.9957453Z
updated_at: 2026-12-30T00:43:47.9067306Z
completed_at: 2026-12-30T00:43:47.9067306Z
reopened_at: null
deleted_at: null
---

Добавить TessaProfile по DOC-01MB1TN8CGKB5CP462DQTQPMDZ, charge-controlled mortar arcs, gravity/fuse, реальные collision contacts и AreaAttack при детонации. Ограничить ammo/cooldown, добавить cluster special и anti-armor Explosive multiplier через shared CombatWorld.

<!-- tasking-decompose:fingerprint=03c9cf7952bdc496ba652235eefdb23c2d4a9601b407847d8a48850579aa047e:index=0 -->
