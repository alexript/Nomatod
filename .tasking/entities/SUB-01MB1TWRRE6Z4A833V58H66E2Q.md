---
schema: 1
id: SUB-01MB1TWRRE6Z4A833V58H66E2Q
kind: subtask
title: Добавить векторную smoke-сцену и проверку масштабирования
priority: 10
parent: TSK-01MB1KNDYFW078P1XHPQDS309P
depends_on:
    - SUB-01MB1TWRRE6Z4A833V56HVJDZY
result: 'Добавлен app::Frame с Scene; Game::render(interpolation, &mut Frame) заполняет сцену перед GPU render. Внутренний FrameOutput связывает WindowAction и Scene, run_window сохраняет прежний API, render_frame выбирает render_scene или обычный clear. Добавлен --vector-smoke по DOC-01MB1TTCTZ8JMP3TX20P23GRKE: Arden polygon/scope, Mira circle stroke, Tessa fill, cyan polyline, cubic amber curve и coral hazard. Сцена проверяет tessellation, три раза present при 1280x720, resize до 900x600 и ещё три present с 4x MSAA. Реальная проверка: Vector smoke passed: fills, strokes, lines, curves, 4x MSAA, two sizes, 6 presents. Пройдены 48 tests, Clippy/fmt, game smoke, input smoke и обычный запуск.'
created_at: 2026-12-29T21:21:55.4706497Z
updated_at: 2026-12-29T21:38:20.0060198Z
completed_at: 2026-12-29T21:38:20.0060198Z
reopened_at: null
deleted_at: null
---

Связать Game::render с Frame/Scene и добавить --vector-smoke с заливками, контурами, линиями и кривыми из визуального свода. Прогнать реальную сцену на двух разрешениях с resize/present и проверить читаемость/отсутствие растровых ресурсов.

<!-- tasking-decompose:fingerprint=508c4be8c3d07d2c66be547f5e347dc82dbcf7b500646a432fb77fe7b9109abb:index=2 -->
