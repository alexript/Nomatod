---
schema: 1
id: SUB-01MB351RTC0901FDBDHT5Q7B0M
kind: subtask
title: Реализовать четыре механики врагов биома 2
priority: 30
parent: TSK-01MB1KV7BHCPER0W7702ZX7QH9
result: 'Добавлены biome2_enemies.json и Biome2EnemyCatalog/Biome2Enemy. Charger выполняет горизонтальный рывок 12 tick, Mortar создаёт три области по locked target, Drifter делает collision-safe фазовый сдвиг после урона, MineLayer отступает и закладывает мину с детонацией через 45 tick. Используются общие EnemyActor/EnemyAi/CombatWorld. Каталог проверяет movement/attack family/vector appearance и бюджеты HP<=90/damage<=16 для артефактов 1–2. Пять unit-тестов проверяют реальные механики, стены и попадания. Добавлен validate_biome2_levels для эксклюзивности. Проверки: fmt/clippy, cargo test --workspace (247 тестов), --enemy-smoke. Коммит d5aeb64.'
created_at: 2026-12-30T09:38:39.5640521Z
updated_at: 2026-12-30T09:45:45.7890213Z
completed_at: 2026-12-30T09:45:45.7890213Z
reopened_at: null
deleted_at: null
---

Добавить четыре новых архетипа с силуэтами и fixed-tick поведением: наземный Charger с телеграфируемым рывком, летающий Mortar с залпом по зафиксированной области, фазовый Drifter с боковым сдвигом после урона и наземный MineLayer с минами задержки и отступлением. Настроить силу под артефакты уровней 1–2 и покрыть механики unit-тестами.

<!-- tasking-decompose:fingerprint=2a760ac9f76733f8d044d3a10b08df4ff966f52bd856d214d59a57961738e690:index=0 -->
