---
schema: 1
id: TSK-01MB1KND1RTGVVSSCSF0ZQD06X
kind: task
title: Реализовать инициализацию и жизненный цикл wgpu
priority: 10
parent: STO-01MB1KJVAZ0WN1Y7VE2JDYVYDS
depends_on:
    - TSK-01MB1KNCWMF262RQNHW0M2S52M
result: 'Жизненный цикл wgpu реализован двумя подзадачами. Коммиты: 050a734 (Renderer, adapter/device/queue/surface/swapchain, формат/present mode, resize и SurfaceError recovery) и a52cb26 (интеграция с Arc<Window>, resume/suspend, recreate при сбое и graphics smoke). Пустое окно очищается и стабильно показывает кадры. Реальный Windows smoke подтвердил resize, minimize, restore и последующий present без зависаний. Все стандартные проверки workspace пройдены.'
created_at: 2026-12-29T19:15:34.0722268Z
updated_at: 2026-12-29T20:32:23.3273054Z
completed_at: 2026-12-29T20:32:07.7579549Z
reopened_at: null
deleted_at: null
---

Добавить выбор адаптера, device/queue, surface и swapchain, настройку формата и present mode, resize и восстановление после потери surface/device с понятными ошибками. Критерий: пустое окно стабильно отображается и переживает resize/minimize на поддерживаемых ОС.
