---
schema: 1
id: SUB-01MB31VSD18TS8N3K3YK9WBN7W
kind: subtask
title: Реализовать четыре механики врагов биома 1
priority: 30
parent: TSK-01MB1KV70HSZ0ZQVZEFVNYK1CA
result: 'Добавлены biome1_enemies.json и Biome1EnemyCatalog/Biome1Enemy с четырьмя механиками: Pouncer совершает прыжок при melee телеграфе, Evader отступает от близкой цели и стреляет, ZoneWarden создаёт область после длинного телеграфа, Guardian отвечает контрударом через 24 tick после урона. Используются общие EnemyAi/EnemyActor/CombatWorld; EnemyActor получил step_with_attacks и character_mut. Каталог валидирует движение/attack family, vector appearance и обучающие бюджеты HP<=60/damage<=12. Пять unit-тестов покрывают разные реакции и реальные попадания. Проверки: fmt/clippy, cargo test --workspace (235 тестов), --enemy-smoke. Коммит e243102.'
created_at: 2026-12-30T08:42:57.8252682Z
updated_at: 2026-12-30T08:59:01.1738942Z
completed_at: 2026-12-30T08:59:01.1738942Z
reopened_at: null
deleted_at: null
---

Добавить четыре новых архетипа первого биома с разными перемещением и атаками: наземный преследователь с прыжковой атакой, летающий стрелок с уклонением, стационарный зональный контроллер и мобильный защитник с телеграфируемым контрударом. Настроить обучающие HP/урон/телеграфы без recolor-only типов, использовать общие fixed-tick combat/AI API и покрыть разные реакции игрока unit-тестами.

<!-- tasking-decompose:fingerprint=310093461092d4ebe762d3ef5a3782eadff92df8a423384c9a0a0bb34b09b94c:index=0 -->
