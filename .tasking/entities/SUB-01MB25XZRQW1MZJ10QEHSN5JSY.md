---
schema: 1
id: SUB-01MB25XZRQW1MZJ10QEHSN5JSY
kind: subtask
title: Реализовать управляемую областную атаку Mira
priority: 20
parent: TSK-01MB1KRD03T2P9SGAHZ54BB7G6
result: 'Добавлена механика Mira, коммит e9f5fc5. MiraProfile соответствует профилю: HP85/run7.2/accel42/air0.90/jump13.2/Graceful, rune staff Arcane compatibility1.20. MageCombat управляет resonance, guided bolt (cost10, steering к обновлённой target position, detonation через CombatWorld area) и special area (cost35, radius3, telegraph12 ticks, cooldown60). События GuidedLaunched/Detonated и AreaTelegraphed/Detonated доступны visuals/UI/audio; формулировка — технологический resonance/rune staff. Три теста проверяют профиль, group AoE/resource/cooldown и наведение на новую цель с shared Arcane damage. Все стандартные проверки и 184 теста прошли.'
created_at: 2026-12-30T00:34:49.7519915Z
updated_at: 2026-12-30T00:37:18.5003122Z
completed_at: 2026-12-30T00:37:18.5003122Z
reopened_at: null
deleted_at: null
---

Добавить MiraProfile по DOC-01MB1TN8CGKB5CP462DQTQPMDZ, rune staff с управляемым энергетическим projectile, resonance resource и special area detonation с радиусом/cooldown через CombatWorld. Fixed ticks, Arcane damage и научно-техническая формулировка эффектов.

<!-- tasking-decompose:fingerprint=0e16bd72869f8fdd7dfd40aa6d5dd86fa1aea0f3ba013acf47e7ec2f645c9fcc:index=0 -->
