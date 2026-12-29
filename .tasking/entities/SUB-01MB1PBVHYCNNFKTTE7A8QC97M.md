---
schema: 1
id: SUB-01MB1PBVHYCNNFKTTE7A8QC97M
kind: subtask
title: Реализовать ресурсы и восстановление Renderer wgpu
priority: 10
parent: TSK-01MB1KND1RTGVVSSCSF0ZQD06X
result: Добавлен модуль syringa_p::graphics с Renderer, Color, RenderOutcome и GraphicsError. Реализованы создание surface из Arc<Window>, выбор high-performance совместимого адаптера, device/queue, sRGB формата, FIFO present mode и alpha mode, настройка SurfaceConfiguration. Resize обновляет размеры swapchain; нулевой размер пропускает рендеринг. Реализованы очистка кадра и present, повторная конфигурация и acquire при Lost/Outdated, пропуск Timeout, диагностика OutOfMemory/Other. Добавлены pollster 0.4 и wgpu 26.0.1 без default features с dx12/gles/metal/vulkan/wgsl; версия сохраняет MSRV 1.85. Пройдены cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings и cargo test --workspace.
created_at: 2026-12-29T20:02:46.97451Z
updated_at: 2026-12-29T20:19:58.2986865Z
completed_at: 2026-12-29T20:19:58.2986865Z
reopened_at: null
deleted_at: null
---

Добавить wgpu/pollster и модуль graphics: выбор адаптера, device/queue, surface, формат и present mode, конфигурация swapchain, resize с нулевым размером, очистка кадра и обработка SurfaceError Lost/Outdated/Timeout/OutOfMemory с повторной конфигурацией и понятными ошибками.

<!-- tasking-decompose:fingerprint=ddb7a69debcf50e936db23f19511c73b49086aa08bd689e02df72eef564bb546:index=0 -->
