---
schema: 1
id: SUB-01MB1TWRRE6Z4A833V56HVJDZY
kind: subtask
title: Реализовать GPU pipeline векторной сцены
priority: 10
parent: TSK-01MB1KNDYFW078P1XHPQDS309P
depends_on:
    - SUB-01MB1TWRRE6Z4A833V531A5536
result: 'Добавлен WGSL vector shader и VectorGpu: vertex/index buffers с capacity growth, RGBA vertex layout, alpha blending, camera uniform/bind group и 4x MSAA texture с resolve в surface. Camera aspect пересчитывается из фактического WindowSize на каждом render_scene; world_height сохраняет пропорции при resize. Renderer получил render_scene, tessellation/upload/draw_indexed и GraphicsError::Vector; обычный clear render сохранён. MSAA пересоздаётся на resize. VectorVertex реализует Pod/Zeroable через прямой bytemuck. Пройдены cargo fmt, Clippy -D warnings, cargo test --workspace (48 passed) и реальный window smoke на GPU: resize, minimize, restore, present.'
created_at: 2026-12-29T21:21:55.4706497Z
updated_at: 2026-12-29T21:32:45.2745616Z
completed_at: 2026-12-29T21:32:45.2745616Z
reopened_at: null
deleted_at: null
---

Добавить WGSL shader, vertex/index buffers, alpha blending, camera/uniform координатные преобразования, resolution-independent scaling и сглаживание. Интегрировать tessellated Scene в существующий Renderer с resize-safe отрисовкой.

<!-- tasking-decompose:fingerprint=508c4be8c3d07d2c66be547f5e347dc82dbcf7b500646a432fb77fe7b9109abb:index=1 -->
