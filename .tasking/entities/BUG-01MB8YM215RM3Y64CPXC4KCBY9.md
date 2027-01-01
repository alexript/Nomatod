---
schema: 1
id: BUG-01MB8YM215RM3Y64CPXC4KCBY9
kind: bug
title: Принять Overview audio worker полными проверками
priority: 30
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
depends_on:
    - BUG-01MB8YM215RM3Y64CPXAS3PSAG
result: 'Приёмка зафиксирована коммитом 589ed5b Accept native Overview audio worker (empty acceptance commit); реализация в 84759e2 и 2b735b1. Native Overview 120 presented frames: 0 underrun/rebuffer/repeats/stream/pump/budget errors; steady tempo played=17.160 s vs wall=17.143 s (ошибка 0.0172 s); produced=846784, consumed=830400, queued=16384, accounting error=0; latest-only channel=1, 125 snapshots consumed, 997 coalesced. Отчёт target/audio-diagnostics/overview-worker/native_overview_smoke.json. Повторяемые CPU/GPU profiles: target/audio-diagnostics/overview-worker/before.json и after.json; после сохраняет те же 44058 vertices/92958 indices, advance mean 1.017 ms, STFT 0.810 ms, tessellation 146.593 ms, но production выполняется worker и не ждёт UI. Native game operator-menu-smoke прошёл 120 кадров с 0 underrun/rebuffer/budget/stream/pump errors. CLI editor scenario-smoke прошёл на одном EditorApp: 8 tracks/8 patches, 8 активных голосов, SFX over music, WAV/SVG/PNG export. Полные cargo fmt --all -- --check, git diff --check, cargo clippy --workspace --all-targets -- -D warnings и cargo test --workspace -- --test-threads=1 зелёные на 2b735b1: 252 Nomatod unit + 6 bin + integrations, 72 editor unit + integrations, 196 engine unit + integrations + 4 doctests. Rust ownership исключает data races; worker-owned output, bounded SPSC/request-response, нет неограниченных очередей; offscreen profiler создаёт GPU device только как отдельный явный headless тест, native окна используют существующий Renderer. Ресурсы: все сборки последовательно с CARGO_BUILD_JOBS=2, тесты --test-threads=1. git status чистый.'
created_at: 2027-01-01T15:41:45.3816275Z
updated_at: 2027-01-01T17:26:32.6002609Z
completed_at: 2027-01-01T17:26:32.6002609Z
reopened_at: null
deleted_at: null
---

Финальная часть BUG-01MB8XWK7WN5DH938HK9S7927M, зависит от интеграции. Прогнать реальный native Overview stress до/после и зафиксировать 0 underrun/repeats, корректный tempo и актуальные визуализации без backlog. Проверить отсутствие data races, второго wgpu device и неограниченных очередей; ресурсы CARGO_BUILD_JOBS<=2, последовательные сборки. Выполнить cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace и соответствующие editor/game smoke. Исправить найденные в рамках задачи регрессии, обновить документацию при необходимости, коммит и итоговые пути к target-отчётам.

<!-- tasking-decompose:fingerprint=5429adfe825e9edcaf49b24509dd108f427d97f790ffb16884c153a1af85b41d:index=2 -->
