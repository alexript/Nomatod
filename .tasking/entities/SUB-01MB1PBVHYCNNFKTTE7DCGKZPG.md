---
schema: 1
id: SUB-01MB1PBVHYCNNFKTTE7DCGKZPG
kind: subtask
title: Интегрировать wgpu с оконным циклом
priority: 10
parent: TSK-01MB1KND1RTGVVSSCSF0ZQD06X
depends_on:
    - SUB-01MB1PBVHYCNNFKTTE7A8QC97M
result: 'run_window теперь хранит Arc<Window> и Renderer. GPU ресурсы создаются на resumed, освобождаются на suspended, resize обновляет surface, minimize с нулевым размером пропускает кадры. При восстановимой ошибки surface/device renderer пересоздаётся и кадр повторяется один раз; OutOfMemory завершает цикл с GraphicsError. Добавлены WindowAction::Resize и SetMinimized для управления окном. --window-smoke автоматически проходит три presented кадра, resize, minimize, restore и завершается после нового present только при достижении конечной стадии. Реальная проверка Windows: Window smoke passed: resize, minimize, restore, present. Пройдены cargo fmt, Clippy -D warnings, cargo test --workspace и обычный запуск.'
created_at: 2026-12-29T20:02:46.97451Z
updated_at: 2026-12-29T20:32:07.7579549Z
completed_at: 2026-12-29T20:32:07.7579549Z
reopened_at: null
deleted_at: null
---

Связать Arc<Window> и Renderer в run_window, инициализировать и пересоздавать графические ресурсы при resume/device failure, обновлять surface при resize, пропускать minimize и добавить реальный graphics smoke с очисткой окна и завершением без зависаний.

<!-- tasking-decompose:fingerprint=ddb7a69debcf50e936db23f19511c73b49086aa08bd689e02df72eef564bb546:index=1 -->
