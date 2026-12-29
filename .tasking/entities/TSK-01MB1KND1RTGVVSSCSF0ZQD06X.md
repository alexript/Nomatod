---
schema: 1
id: TSK-01MB1KND1RTGVVSSCSF0ZQD06X
kind: task
title: Реализовать инициализацию и жизненный цикл wgpu
priority: 10
parent: STO-01MB1KJVAZ0WN1Y7VE2JDYVYDS
depends_on:
    - TSK-01MB1KNCWMF262RQNHW0M2S52M
created_at: 2026-12-29T19:15:34.0722268Z
updated_at: 2026-12-29T20:32:07.7579549Z
completed_at: 2026-12-29T20:32:07.7579549Z
reopened_at: null
deleted_at: null
---

Добавить выбор адаптера, device/queue, surface и swapchain, настройку формата и present mode, resize и восстановление после потери surface/device с понятными ошибками. Критерий: пустое окно стабильно отображается и переживает resize/minimize на поддерживаемых ОС.
