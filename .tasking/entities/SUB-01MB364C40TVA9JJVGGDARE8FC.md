---
schema: 1
id: SUB-01MB364C40TVA9JJVGGDARE8FC
kind: subtask
title: Реализовать пространственные механики биома 3
priority: 30
parent: TSK-01MB1KV7NT50PTAJFGXZHVJVCH
result: 'Добавлены biome3_enemies.json и Biome3EnemyCatalog/Biome3Enemy. Bulwark снижает Kinetic до 35%, Prism Electric/Energy до 40%, остальные специализации наносят полный урон без неуязвимости. Orbit движется перпендикулярно цели и создаёт 4 радиальные области, Spiker выпускает 4 линейные области с интервалом 6 tick. Каталог валидирует HP<=110/damage<=20, movement и attack family; добавлен validate_biome3_levels. Четыре unit-теста проверяют митигaцию, орбиту, залп и последовательные области. Проверки: fmt/clippy, cargo test --workspace (254 теста), --enemy-smoke. Коммит 4684b5c.'
created_at: 2026-12-30T09:57:33.4401858Z
updated_at: 2026-12-30T10:08:59.5478871Z
completed_at: 2026-12-30T10:08:59.5478871Z
reopened_at: null
deleted_at: null
---

Добавить Bulwark с частичной митигaцией Kinetic, Prism с митигaцией Electric/Energy, Orbit с круговым движением и радиальным залпом и Spiker с последовательными линейными областями. Все типы получают урон по другим специализациям без жёсткой неуязвимости. Настроить fixed-tick атаки и силу под доступные артефакты, покрыть unit-тестами.

<!-- tasking-decompose:fingerprint=aa3e191687c5b9cfe55edffb7ca834fc7a9c2757e9cff6da5a59c4fcf17906b9:index=0 -->
