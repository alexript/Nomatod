---
schema: 1
id: SUB-01MB42HBH1JN8T1J48HNJFBT62
kind: subtask
title: Подключить уровни 2–5 к GameplaySession
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
result: Уровни 2–5 имеют route validators, но не production-сессии. Адаптация разделена на общую campaign room с уровнем 2 и отдельные runtime-варианты уровней 3, 4 и 5.
created_at: 2026-12-30T18:13:58.9452265Z
updated_at: 2026-12-30T18:15:48.5883301Z
completed_at: 2026-12-30T18:15:48.5883301Z
reopened_at: null
deleted_at: null
---

Расширить GameplaySession выбором Level runtime по стабильному level id для уровней 2–5, сохранив общий fixed-tick ввод, pause, смерть/retry, эвакуацию, награды и синхронизацию инвентаря без параллельных игровых правил. Подключить выбранный уровень из CampaignFlow. Критерий: все пять уровней запускаются в production application и имеют reproducible route к эвакуации через существующие runtime validators, retry восстанавливает правильный уровень, валидаторы и стандартные проверки проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=c16aa42d07edf96da69532117d502db0f5d981993fbc68a09ca2cd5824255c72:index=0 -->
