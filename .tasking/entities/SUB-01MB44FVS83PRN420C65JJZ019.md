---
schema: 1
id: SUB-01MB44FVS83PRN420C65JJZ019
kind: subtask
title: Подключить смену оружия и улучшений к вводу
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
created_at: 2026-12-30T18:48:07.2087407Z
updated_at: 2026-12-30T18:48:07.2087407Z
completed_at: null
reopened_at: null
deleted_at: null
---

Добавить WeaponNext/WeaponPrevious и применение улучшений в общую GameplaySession через InputSnapshot для всех уровней. Использовать BrigadeInventory/ArtifactRegistry и реальные projectile/characteristics без параллельных правил, сохранять active operator и energy fraction. Критерий: клавиатура и геймпад меняют оружие циклически в обе стороны, выстрелы и характеристики соответствуют выбранному артефакту, несовместимые предметы отклоняются, fixed-tick тесты и стандартные проверки проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=210b21fa0a0bd38b028746956073c8b300caa89c5c4f00f08a5738231b6b2e3f:index=0 -->
