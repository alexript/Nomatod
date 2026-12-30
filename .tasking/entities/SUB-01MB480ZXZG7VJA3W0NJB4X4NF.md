---
schema: 1
id: SUB-01MB480ZXZG7VJA3W0NJB4X4NF
kind: subtask
title: Подключить сохранение прогресса и настроек
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
created_at: 2026-12-30T19:49:54.2392819Z
updated_at: 2026-12-30T19:49:54.2392819Z
completed_at: null
reopened_at: null
deleted_at: null
---

Подключить SaveStore/GameSettings к production NomatodApplication: загрузка при старте с обработкой повреждённых файлов, атомарное сохранение прогресса кампании, разблокировки уровней, арсенала/loadouts, выбранного оператора и настроек. Синхронизировать изменения после результатов, экипировки и SettingsMenu. Критерий: перезапуск восстанавливает прогресс и настройки, повреждённый primary восстанавливается из backup без потери приложения, save smoke и стандартные проверки проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=9166e705e1f7e51cf1da2e009eaa0cc4ca61e22bacdb3b109f5f8257c8837897:index=0 -->
