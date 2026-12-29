---
schema: 1
id: SUB-01MB1PBVHYCNNFKTTE7DCGKZPG
kind: subtask
title: Интегрировать wgpu с оконным циклом
priority: 10
parent: TSK-01MB1KND1RTGVVSSCSF0ZQD06X
depends_on:
    - SUB-01MB1PBVHYCNNFKTTE7A8QC97M
created_at: 2026-12-29T20:02:46.97451Z
updated_at: 2026-12-29T20:02:46.97451Z
completed_at: null
reopened_at: null
deleted_at: null
---

Связать Arc<Window> и Renderer в run_window, инициализировать и пересоздавать графические ресурсы при resume/device failure, обновлять surface при resize, пропускать minimize и добавить реальный graphics smoke с очисткой окна и завершением без зависаний.

<!-- tasking-decompose:fingerprint=ddb7a69debcf50e936db23f19511c73b49086aa08bd689e02df72eef564bb546:index=1 -->
