---
schema: 1
id: SUB-01MB41QP6DVGE7AVAJV8AR0PEZ
kind: subtask
title: Подключить векторный gameplay и интерактивную приёмку
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
depends_on:
    - SUB-01MB44FVS83PRN420C65NM2AEK
result: Векторный gameplay renderer и сквозная интерактивная приёмка разделены на отдельные задачи.
created_at: 2026-12-30T17:59:57.901475Z
updated_at: 2026-12-30T19:10:42.7410943Z
completed_at: 2026-12-30T19:10:42.7410943Z
reopened_at: null
deleted_at: null
---

Отрисовать production GameplaySession существующими векторными окружением, персонажами, врагами, боссами, VFX, камерой и HUD для всех пяти уровней. Подключить кадровый render без влияния на fixed-tick результат. Провести interactive smoke: обычный запуск, выбор оператора клавиатурой/геймпадом, движение/огонь, pause/resume, смерть/retry, эвакуация/continue без auto-exit. Критерий: игровые элементы видны в окне на всех уровнях, пользовательский сценарий подтверждён в реальном приложении, fmt/clippy/tests и smoke зелёные; результат закоммичен.

<!-- tasking-decompose:fingerprint=aaa422107cc5e45ea8784a33811dff6088dab258b20113e90254ae2f34f43daa:index=2 -->
