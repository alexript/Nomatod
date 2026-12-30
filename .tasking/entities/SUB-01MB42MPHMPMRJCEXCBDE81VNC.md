---
schema: 1
id: SUB-01MB42MPHMPMRJCEXCBDE81VNC
kind: subtask
title: Подключить уровень 3 к campaign room
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
depends_on:
    - SUB-01MB42MPHMPMRJCEXCBA2EQ9YX
created_at: 2026-12-30T18:15:48.5320767Z
updated_at: 2026-12-30T18:15:48.5320767Z
completed_at: null
reopened_at: null
deleted_at: null
---

Добавить Biome3Encounter в общую CampaignRoom/GameplaySession с полным fixed-tick вводом, боем, pickups/checkpoint, наградами, смертью/retry и эвакуацией. Критерий: level.biome3 запускается в production application и имеет воспроизводимый маршрут к эвакуации, retry восстанавливает encounter, существующие level3 validators и стандартные проверки проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=6bc5f28f88747fc395603f46e4a187bb62925c35ebac91d0c9736d4c6b68b25b:index=1 -->
