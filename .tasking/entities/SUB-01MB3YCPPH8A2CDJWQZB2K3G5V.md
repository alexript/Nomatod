---
schema: 1
id: SUB-01MB3YCPPH8A2CDJWQZB2K3G5V
kind: subtask
title: Провести сквозную приёмку обычного запуска
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
depends_on:
    - SUB-01MB480ZXZG7VJA3W0NM3T2XXV
created_at: 2026-12-30T17:01:32.2410205Z
updated_at: 2026-12-30T19:50:12.4017797Z
completed_at: null
reopened_at: null
deleted_at: null
---

Добавить interactive acceptance без scripted gameplay: запуск nomatod.exe без флагов, меню и выбор оператора клавиатурой/геймпадом, старт уровня, движение и огонь, pause/resume, смерть/retry, эвакуация/continue, сохранение и выход через меню. Проверить все пять уровней в production application и отсутствие автоматического завершения; сохранить --regression-smoke для headless проверок. Критерий: пользовательский сценарий эпика подтверждён в реальном окне, fmt/clippy/tests/regression зелёные, найденные интеграционные дефекты исправлены; результат закоммичен.
