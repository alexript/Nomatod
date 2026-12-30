---
schema: 1
id: SUB-01MB45S7H22XM66J8CK4GWHNZV
kind: subtask
title: Провести интерактивную приёмку пяти уровней
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
depends_on:
    - SUB-01MB45S7H22XM66J8CK1RB9GXC
created_at: 2026-12-30T19:10:42.7220065Z
updated_at: 2026-12-30T19:10:42.7220065Z
completed_at: null
reopened_at: null
deleted_at: null
---

Проверить обычный nomatod.exe без флагов: выбор оператора клавиатурой/геймпадом, движение и огонь, pause/resume, смерть/retry, эвакуация/continue и выход через меню на всех пяти уровнях. Подтвердить отсутствие auto-exit и корректный векторный gameplay в реальном окне; сохранить --regression-smoke. Критерий: пользовательский сценарий подтверждён реальным окном и скриншотами/снимками состояния, найденные интеграционные дефекты исправлены, fmt/clippy/tests/regression зелёные; результат закоммичен.

<!-- tasking-decompose:fingerprint=4fe31316b9cd5fb92ebcb81cf7eb03d49d0549b711d76351d202ac6c0768ac1c:index=1 -->
