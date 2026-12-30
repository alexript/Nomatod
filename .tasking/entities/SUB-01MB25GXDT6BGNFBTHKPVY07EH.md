---
schema: 1
id: SUB-01MB25GXDT6BGNFBTHKPVY07EH
kind: subtask
title: Реализовать точную винтовку и специальный выстрел Arden
priority: 20
parent: TSK-01MB1KRCPVYTQWC4E6TFK76VAP
result: 'Добавлена механика Arden, коммит c0f7038. ArdenProfile соответствует DOC-01MB1TN8CGKB5CP462DQTQPMDZ: HP90, run8.8, accel58, air0.65, jump12.5, Precise, kinetic rifle compatibility1.20. MarksmanCombat использует fixed-tick semi-auto rifle (damage22/speed36/long lifetime), weak-point x2 через DamagePacket, charged special (15–45 ticks, focus25, cooldown90, speed48, piercing2, charge-scaled damage). MarksmanShot.spawn использует CombatWorld. Три теста проверяют профиль, charge/resource/cooldown и попадание на 30 units с weak-point final damage. Все стандартные проверки и 181 тест прошли.'
created_at: 2026-12-30T00:27:41.3707374Z
updated_at: 2026-12-30T00:30:10.1137Z
completed_at: 2026-12-30T00:30:10.1137Z
reopened_at: null
deleted_at: null
---

Добавить параметры Arden по DOC-01MB1TN8CGKB5CP462DQTQPMDZ: HP90/run8.8/accel58/air0.65/jump12.5/Precise, semi-auto precision rifle, высокая дальность/weak-point multiplier и charged special с focus resource/cooldown. Использовать shared CombatWorld/DamagePacket и fixed ticks.

<!-- tasking-decompose:fingerprint=2a3a244c84268e26e40698639f0332f96c50f6f9ee29cb4b6338a09b2c03913f:index=0 -->
