---
schema: 1
id: SUB-01MB26SSZFNMZCMTZB78MY8BZY
kind: subtask
title: Реализовать комбо и защитный приём Jae
priority: 20
parent: TSK-01MB1KRDKWZFR632346RV5BFW4
result: 'Добавлена механика Jae, коммит eefdbc2. JaeProfile: HP115/run9.5/accel70/air0.60/jump13/Aggressive, gauntlet Kinetic compatibility1.25. FighterCombat имеет 3-hit combo с разными startup/active/recovery, buffered attacks, escalating damage12/16/24 и hurtbox через CombatWorld.spawn_melee. Timed guard 45 ticks + cooldown90 снижает входящий multiplier до0.35 и заканчивается, без invulnerability. Четыре теста проверяют профиль, startup→active ближний hit, buffered stages0/1/2 и finite guard. Все стандартные проверки и 192 теста прошли.'
created_at: 2026-12-30T00:50:01.3278823Z
updated_at: 2026-12-30T00:51:59.0257532Z
completed_at: 2026-12-30T00:51:59.0257532Z
reopened_at: null
deleted_at: null
---

Добавить JaeProfile по DOC-01MB1TN8CGKB5CP462DQTQPMDZ, трёхударное combo с startup/active/recovery, buffered input, escalating melee hurtbox/damage через CombatWorld и timed guard с damage reduction/cooldown вместо invulnerability.

<!-- tasking-decompose:fingerprint=174a19b5d19dee3254d6127ede71b8819456779cbca9d3fb542bebc6c036d4b7:index=0 -->
