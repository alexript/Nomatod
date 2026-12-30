---
schema: 1
id: SUB-01MB41QP6DVGE7AVAJV5628X1V
kind: subtask
title: Создать gameplay-сессию первого уровня
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
created_at: 2026-12-30T17:59:57.901475Z
updated_at: 2026-12-30T17:59:57.901475Z
completed_at: null
reopened_at: null
deleted_at: null
---

Добавить production GameplaySession поверх существующих Level1Runtime/VerticalSliceRoom и подключить её к NomatodApplication после Briefing. Реализовать fixed-tick InputSnapshot для движения, прыжков, огня и взаимодействия выбранным оператором, pause/resume, смерть/retry и эвакуацию через существующий show_result без scripted input в production. Сохранять выбор оператора и инвентарь, не дублировать игровые правила. Критерий: первый уровень проходится и повторяется в fixed-tick тестах с клавиатурой/геймпадом, результаты доходят до UI, FPS не меняет исход, стандартные проверки проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=aaa422107cc5e45ea8784a33811dff6088dab258b20113e90254ae2f34f43daa:index=0 -->
