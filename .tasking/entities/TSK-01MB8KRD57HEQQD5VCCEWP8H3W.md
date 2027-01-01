---
schema: 1
id: TSK-01MB8KRD57HEQQD5VCCEWP8H3W
kind: task
title: Реализовать wgpu mesh renderer с depth и совместимостью с векторным UI
priority: 2011
parent: STO-01MB8KPJ83NXX4XRYBA2KRJM65
depends_on:
    - TSK-01MB8KRC47DEZJS50ME700JKT3
created_at: 2027-01-01T12:31:53.5111128Z
updated_at: 2027-01-01T12:36:40.8060025Z
completed_at: null
reopened_at: null
deleted_at: null
---

Добавить GPU vertex/index buffers, pipeline, depth target, непрозрачный и детерминированно сортируемый прозрачный проходы, resize/surface recovery и композицию mesh world с существующим векторным HUD/UI. Обеспечить корректный Z-order моделей, attachments, telegraphs и background layers без z-fighting. Готово реальным оконным smoke и offscreen кадром с пересекающимися объёмными объектами и UI на Windows, Linux и macOS через доступные проверки.
