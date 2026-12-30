---
schema: 1
id: SUB-01MB42MPHMPMRJCEXCBA2EQ9YX
kind: subtask
title: Выделить общую campaign room и подключить уровень 2
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
created_at: 2026-12-30T18:15:48.5320767Z
updated_at: 2026-12-30T18:15:48.5320767Z
completed_at: null
reopened_at: null
deleted_at: null
---

Обобщить существующий VerticalSliceRoom в production CampaignRoom с общими CompiledLevel, LevelSession, CombatWorld, InputSnapshot, инвентарём, смертью/retry и результатами, не меняя поведение уровня 1. Подключить Biome2Encounter и level.biome2 к GameplaySession с выбором по CampaignFlow. Критерий: уровни 1 и 2 работают через одну базовую реализацию, уровень 2 запускается и эвакуируется в production application, retry восстанавливает Biome2Encounter и inventory, существующие level1/level2 валидаторы и стандартные проверки проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=6bc5f28f88747fc395603f46e4a187bb62925c35ebac91d0c9736d4c6b68b25b:index=0 -->
