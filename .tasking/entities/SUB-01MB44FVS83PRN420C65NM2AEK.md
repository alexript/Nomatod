---
schema: 1
id: SUB-01MB44FVS83PRN420C65NM2AEK
kind: subtask
title: Подключить шесть уникальных механик операторов
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
depends_on:
    - SUB-01MB44FVS83PRN420C65JJZ019
created_at: 2026-12-30T18:48:07.2087407Z
updated_at: 2026-12-30T18:48:07.2087407Z
completed_at: null
reopened_at: null
deleted_at: null
---

Интегрировать существующие MarksmanCombat, MageCombat, BombardierCombat, FighterCombat, RoboticistCombat и GeneralistCombat в общую GameplaySession для всех пяти уровней. Подключить Action::Special и особенности основного огня через клавиатуру/геймпад, общие CombatWorld и события без дублирования механик. Критерий: каждый оператор использует свою механику на любом уровне, fixed-tick тесты подтверждают реальные спецатаки/дронов/ближний бой и отсутствие смены оператора во время попытки, стандартные проверки проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=210b21fa0a0bd38b028746956073c8b300caa89c5c4f00f08a5738231b6b2e3f:index=1 -->
