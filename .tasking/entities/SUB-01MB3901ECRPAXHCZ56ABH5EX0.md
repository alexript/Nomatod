---
schema: 1
id: SUB-01MB3901ECRPAXHCZ56ABH5EX0
kind: subtask
title: Реализовать честные механики финального биома
priority: 30
parent: TSK-01MB1KV8CPEVFMKR7E4E7T4B8P
result: 'Добавлены biome5_enemies.json и Biome5EnemyCatalog/Biome5Enemy. Aegis снижает Kinetic/Explosive до 50%, Nullifier Arcane/Energy до 50% и делает collision-safe фазовый сдвиг. Overlord меняет dash на радиальные 4 области после потери половины HP, Harbinger движется по орбите и получает 150% урона в 24-tick окне после залпа. Каталог валидирует HP<=150/damage<=24 и attack family; добавлен validate_biome5_levels. Четыре unit-теста подтверждают уязвимости сборок, смену фаз, радиальные атаки и реальное окно урона. Проверки: fmt/clippy, cargo test --workspace (270 тестов), --enemy-smoke. Коммит 81fc13c.'
created_at: 2026-12-30T10:47:37.1648982Z
updated_at: 2026-12-30T11:01:52.3137748Z
completed_at: 2026-12-30T11:01:52.3137748Z
reopened_at: null
deleted_at: null
---

Добавить Aegis с частичной защитой Kinetic/Explosive, Nullifier с защитой Arcane/Energy и фазовым сдвигом, Overlord с разными атаками по фазам здоровья и Harbinger с орбитой, радиальным залпом и уязвимым окном после него. Настроить силу под финальный бюджет экипировки и покрыть fixed-tick тесты уязвимостей.

<!-- tasking-decompose:fingerprint=1083b71e5ef1f8424ffdd7b4ddf8b33bc436f5ce7a85cc613114f4c26e27d153:index=0 -->
