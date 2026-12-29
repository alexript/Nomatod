---
schema: 1
id: SUB-01MB1PBVHYCNNFKTTE7A8QC97M
kind: subtask
title: Реализовать ресурсы и восстановление Renderer wgpu
priority: 10
parent: TSK-01MB1KND1RTGVVSSCSF0ZQD06X
created_at: 2026-12-29T20:02:46.97451Z
updated_at: 2026-12-29T20:02:46.97451Z
completed_at: null
reopened_at: null
deleted_at: null
---

Добавить wgpu/pollster и модуль graphics: выбор адаптера, device/queue, surface, формат и present mode, конфигурация swapchain, resize с нулевым размером, очистка кадра и обработка SurfaceError Lost/Outdated/Timeout/OutOfMemory с повторной конфигурацией и понятными ошибками.

<!-- tasking-decompose:fingerprint=ddb7a69debcf50e936db23f19511c73b49086aa08bd689e02df72eef564bb546:index=0 -->
