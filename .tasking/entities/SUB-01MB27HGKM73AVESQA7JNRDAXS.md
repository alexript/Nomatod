---
schema: 1
id: SUB-01MB27HGKM73AVESQA7JNRDAXS
kind: subtask
title: Реализовать сбалансированный бой Rin
priority: 20
parent: TSK-01MB1KRE7FEYXECCEA5H3GBJYE
result: 'Добавлена механика Rin, коммит d09a8ab. RinProfile: HP100/run8/accel52/air0.65/jump12.5/Balanced; service carbine compatibility1.10, остальные 0.85–1.0, без абсолютного максимума. GeneralistCombat использует WeaponRuntime Burst (3 shots, damage10 Energy, speed20, moderate cooldown/energy) и multi-tool pulse radius1.8/damage16/cost20/cooldown45 через CombatWorld. Значения ниже Arden/Mira/Tessa/Jae specialist peaks и меньших AoE. Три теста покрывают профиль/compatibility, 3 projectiles и close pulse/resource/cooldown. Все стандартные проверки и 199 тестов прошли.'
created_at: 2026-12-30T01:02:58.1643226Z
updated_at: 2026-12-30T01:05:45.0543634Z
completed_at: 2026-12-30T01:05:45.0543634Z
reopened_at: null
deleted_at: null
---

Добавить RinProfile по DOC-01MB1TN8CGKB5CP462DQTQPMDZ, moderate burst service carbine, broad compatibility 0.85–1.10 без абсолютных значений и energy multi-tool pulse меньшего радиуса/урона, чем у профильных специалистов. Использовать WeaponRuntime/CombatWorld fixed ticks.

<!-- tasking-decompose:fingerprint=971c86c6fb66819b62980ad5622e319ac204f6f3dffad9a8cab358555e4a0ba2:index=0 -->
