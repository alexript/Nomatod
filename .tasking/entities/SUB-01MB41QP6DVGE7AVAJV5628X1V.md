---
schema: 1
id: SUB-01MB41QP6DVGE7AVAJV5628X1V
kind: subtask
title: Создать gameplay-сессию первого уровня
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
result: 'Добавлен production GameplaySession поверх VerticalSliceRoom и подключён к NomatodApplication после Briefing. Реальный InputSnapshot управляет движением, прыжком, огнём и взаимодействием; pause останавливает симуляцию, смерть/эвакуация создают ResultModel из комнаты, RestartAttempt перезапускает сессию. Инвентарь синхронизируется при старте, pause, retry и после шагов; исходная loadout сохраняется для retry. Дублирование operator profiles устранено через balance_operators. Добавлены тесты movement/jump/fire/pause/evacuation, реальной смерти/retry и независимости результата от wall-clock tick numbers; прежние UI-маршруты проходят. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (223 Nomatod, 103 syringa-p, 4 doctest); --vertical-slice-smoke; --level1-smoke; --window-smoke. Коммит bac4f54.'
created_at: 2026-12-30T17:59:57.901475Z
updated_at: 2026-12-30T18:13:10.7490224Z
completed_at: 2026-12-30T18:13:10.7490224Z
reopened_at: null
deleted_at: null
---

Добавить production GameplaySession поверх существующих Level1Runtime/VerticalSliceRoom и подключить её к NomatodApplication после Briefing. Реализовать fixed-tick InputSnapshot для движения, прыжков, огня и взаимодействия выбранным оператором, pause/resume, смерть/retry и эвакуацию через существующий show_result без scripted input в production. Сохранять выбор оператора и инвентарь, не дублировать игровые правила. Критерий: первый уровень проходится и повторяется в fixed-tick тестах с клавиатурой/геймпадом, результаты доходят до UI, FPS не меняет исход, стандартные проверки проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=aaa422107cc5e45ea8784a33811dff6088dab258b20113e90254ae2f34f43daa:index=0 -->
