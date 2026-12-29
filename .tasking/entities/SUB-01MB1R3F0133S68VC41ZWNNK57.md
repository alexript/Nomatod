---
schema: 1
id: SUB-01MB1R3F0133S68VC41ZWNNK57
kind: subtask
title: Интегрировать симуляцию с оконным циклом
priority: 10
parent: TSK-01MB1KND7H441HQN6FCDP0BSR9
depends_on:
    - SUB-01MB1R3F0133S68VC41TA8HY0D
    - SUB-01MB1R3F0133S68VC41Y1RX7NE
result: 'Добавлены EngineConfig, Game, EngineError и run_game. Redraw теперь сначала вызывает FixedClock.advance и Game::update для каждого накопленного Tick, затем Game::render(interpolation); после GPU present выдаётся отдельный PlatformEvent::FramePresented. Focus loss/suspend ставят часы на паузу, возврат сбрасывает last_frame и accumulator. Добавлено WindowAction::FocusWindow для явной активации восстановленного окна. Новый --game-smoke минимизирует окно, подтверждает FocusChanged(false), выполняет paused renders без update, восстанавливает и активирует окно, проверяет interpolation и отсутствие catch-up; watchdog предотвращает бесконечный smoke. Реальные проверки Windows: Window smoke passed: resize, minimize, restore, present; Game smoke passed: 2 fixed ticks, pause/resume without catch-up. Пройдены cargo fmt, Clippy -D warnings, cargo test --workspace (9 passed) и обычный запуск.'
created_at: 2026-12-29T20:33:09.1210082Z
updated_at: 2026-12-29T20:46:16.4147458Z
completed_at: 2026-12-29T20:46:16.4147458Z
reopened_at: null
deleted_at: null
---

Связать FixedClock с run_window и Game API: update перед render, render с interpolation, пауза при потере фокуса/suspend и сброс elapsed при возврате. Добавить пользовательский smoke, подтверждающий фиксированные тики и отсутствие наверстывания после паузы.

<!-- tasking-decompose:fingerprint=f79985a228cc4835a6385e36a6673f811fbefcfd752f2574bd4dfda48706c925:index=2 -->
