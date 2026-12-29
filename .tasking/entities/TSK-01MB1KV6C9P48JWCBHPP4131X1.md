---
schema: 1
id: TSK-01MB1KV6C9P48JWCBHPP4131X1
kind: task
title: Реализовать каркас поведения врагов
priority: 10
parent: STO-01MB1KJW99M4BN5A4440KBDW3D
depends_on:
    - TSK-01MB1KNECBR8KAZD4EY85B1S6P
    - TSK-01MB1KRB73ZAP6J2TM02QEB79P
    - TSK-01MB1KRCCP7A135AF2ZBV8W0NF
created_at: 2026-12-29T19:18:43.8499822Z
updated_at: 2026-12-29T23:23:05.081652Z
completed_at: 2026-12-29T23:23:05.081652Z
reopened_at: null
deleted_at: null
---

Добавить состояния AI, обнаружение и потерю цели, телеграфирование атак, движение по платформам/в воздухе, ограничения сенсоров, получение урона и смерть. Поведения настраиваются данными и событиями fixed timestep. Критерий: наземный, летающий и стационарный прототипы работают в тестовой комнате; AI отлаживается визуально и не зависит от FPS.
