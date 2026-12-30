---
schema: 1
id: SUB-01MB31VSD18TS8N3K3YNZBFAP0
kind: subtask
title: Интегрировать врагов в уровень 1 и smoke
priority: 30
parent: TSK-01MB1KV70HSZ0ZQVZEFVNYK1CA
depends_on:
    - SUB-01MB31VSD18TS8N3K3YK9WBN7W
    - SUB-01MB31VSD18TS8N3K3YKFYNP51
result: 'Четыре типа добавлены в vertical_slice.json только на уровень 1 в tutorial order с позициями и first_tick 0/90/180/270; добавлены name/attack строки. Biome1Encounter компилирует реальный Level и создаёт/шагает/рисует типы по расписанию. validate_biome1_levels требует ровно один level 1 с последовательностью Pouncer→Evader→ZoneWarden→Guardian и запрещает типы на других уровнях. --biome1-enemies-smoke проверяет тайминг, 4/5 уникальных архетипов, отклонение неверных кампаний, localization/reward budgets, реакции на геометрию/дистанцию/урон и 2 vector scenes. Проверки: fmt/clippy, cargo test --workspace (238 тестов), --vertical-slice-smoke и --level-loader-smoke. Коммит cec4739.'
created_at: 2026-12-30T08:42:57.8252682Z
updated_at: 2026-12-30T09:14:51.6040551Z
completed_at: 2026-12-30T09:14:51.6040551Z
reopened_at: null
deleted_at: null
---

Добавить data-driven спавны четырёх типов только в уровень 1 с обучающим порядком сложности, ссылками локализации и наградными бюджетами. Добавить валидатор эксклюзивности и --biome1-enemies-smoke: реальные спавны, отличающиеся реакции на дистанцию/платформы/атаки игрока, отсутствие типов на других уровнях и vector smoke всех силуэтов.

<!-- tasking-decompose:fingerprint=310093461092d4ebe762d3ef5a3782eadff92df8a423384c9a0a0bb34b09b94c:index=2 -->
