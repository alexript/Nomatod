---
schema: 1
id: SUB-01MB65GQMWA2VC1V27W2MH4CJ4
kind: subtask
title: Показ панели в Renderer (окно syringa-p) и интеграция в DebugOverlay игры по переключателю
priority: 40
parent: TSK-01MB5R93PBXS8E8AY6QE2W6MA7
depends_on:
    - SUB-01MB65GQMWA2VC1V27VZ243DF1
created_at: 2026-12-31T13:44:33.1806121Z
updated_at: 2026-12-31T13:44:33.1806121Z
completed_at: null
reopened_at: null
deleted_at: null
---

Подзадача 4/4 (финальная приёмочная) задачи TSK-01MB5R93PBXS8E8AY6QE2W6MA7. После завершения этой подзадачи критерии родительской задачи должны выполняться ЦЕЛИКОМ (при закрытии последней подзадачи tasking автоматически закрывает родителя — родительский result заполним через tasking_update сводкой всех 4 коммитов).

1) Окно syringa-p с отображением панели через штатный `Renderer`:
   - Создать бинарник-smoke `crates/syringa-p/src/bin/audio_graphs_smoke.rs` (по образцу `src/bin/spectrogram_render_smoke.rs` и `examples/audio_tap_smoke.rs`): генерирует реальный звук движком (`FmSynth` Music/SFX группы, `Sequencer` с формой и note-event ring, `AudioEffects` с sends на delay/reverb/distortion, `EngineTelemetry` включённым, плюс живой PCM stereo/моно и метрики `OutputMetricsSnapshot` с реалистичным временем рендера, либо офлайн-рендер через `OfflineAudioRenderer`), обновляет `AudioDebugOverlay` в `Live`-режиме на первых кадрах, переключается в `Recording`-режим (на том же накопленном буфере записи PCM + событий, с перемоткой `seek_seconds` и зумом `zoom`) на следующих кадрах и отрисовывает панель через `run_game` -> `Frame::scene_mut()` (штатный путь `Renderer::render_scene`). Smoke показывает не менее 16–24 кадров, проверяет `to_scene`/`tessellate()` и выходит с кодом 0 с печатью сводки. НЕ писать имя игры в файлах syringa-p (`tests/package_boundaries.rs` проверяет `src`, `examples`, `src/bin` и манифест!).
   - Автотест `crates/syringa-p/tests/audio_graphs_renderer.rs` (по образцу `tests/spectrogram_renderer.rs`): запускает бинарник дочерним процессом напрямую (Win/macOS) и под `xvfb-run` на Linux без DISPLAY (если ни DISPLAY, ни xvfb-run — чистый skip с eprintln), проверяет код выхода 0 и маркер успеха в stdout.
   - Добавить запуск `cargo run -p syringa-p --release --bin audio_graphs_smoke` (на Linux под `xvfb-run`) в платформенные smoke-шаги `.github/workflows/ci.yml`.
2) Интеграция в диагностический оверлей игры по переключателю (`crates/nomatod`):
   - Изучить игровой цикл рендеринга (`crates/nomatod/src/application.rs`, `application_audio.rs`, `audio_sfx.rs` `SfxDirector`, `feedback.rs`/`GameFeedback`, `diagnostics.rs`/`DiagnosticsConfig`/`diagnostics_smoke.rs` и CLI-флаги в `main.rs`) — найти существующий переключатель DebugOverlay/диагностики (или добавить согласованный переключатель, например CLI-флаг `--audio-debug-overlay` в `DiagnosticsConfig`/`DiagnosticsConfig::from_args` в syringa-p + клавиша в игре, например F3/другое свободное — проверить занятые клавиши в `controls.rs`/`input` игры, обновить справку/usage строку `main.rs` если там перечисляются флаги).
   - Подключить `EngineTelemetry` к аудиотракту игры (или использовать существующий — проверить, создаётся ли уже `EngineTelemetry` в `application_audio.rs`/`GameFeedback`/`SfxDirector`; ранее в игре есть `SfxDirector::engine_snapshot()` и `AudioOutput::new_with_telemetry`). Телеметрия должна собираться при включённом оверлее с минимальным overhead в остальное время (или по умолчанию без лишних аллокаций — `AudioOutput` tap не должен аллоцировать в callback, тесты GlobalAlloc это подтверждают).
   - В точке, где игра строит диагностическую `Scene` (или поверх сцены кадра в `render`), вызывать `AudioDebugOverlay::draw_overlay(...)` при включённом переключателе; также дать способ переключать `Live`/`Recording` (например клавиша или сохранённый PCM ring последних секунд в игре/оверлее — `LiveAudioBuffer` сам хранит последние секунды записи, поэтому `Recording` показывает накопленный кольцевой буфер!).
   - Проверить автотестом на стороне игры (unit-тест модели интеграции или smoke-режим в `crates/nomatod`, например расширить/добавить `--audio-overlay-smoke` либо unit-тест в `application_audio.rs`/`diagnostics`): построить реальное игровое состояние/объект оверлея, включить переключатель — команды аудиопанели попадают в итоговую игровую `Scene` (сравнить число команд или наличие характерных команд/текста), выключить — панели нет; проверить переключение Live -> Recording и перемотку/масштаб. Не сломать `content_audit.rs` (`resource_file_count == 44`) и остальные хардкод-счётчики сценариев (`--regression-smoke` массив сценариев — если добавляешь сценарий в regression массив, обнови размер массива! Лучше отдельный smoke-флаг без изменения regression массива, чтобы не споткнуться о фокусное окно `enemy AI` при серийном прогоне).
3) Обновить `AGENTS.md` (раздел «Графика и звук» — добавить описание модуля аудиовизуализации и команду запуска окна-проверки), убедиться, что строки таблицы/формата не битые.
4) Обязательные проверки: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, полный `cargo test --workspace` (с сохранением кода возврата, без маскировки через `| tail`; тесты в корне игры пишут сейчас в игнорируемый `target/` — `.gitignore` уже содержит `target/` неякорно, проверить `git status`), локальный запуск `cargo run -p syringa-p --bin audio_graphs_smoke` (реальный GPU `Renderer` на Windows) и smoke игры с включённым аудиооверлеем. Проверить CRLF в изменённых `.rs` (должно быть LF). Сделать `git commit`, получить `git rev-parse --short HEAD` и передать хеш в `tasking_complete`.

<!-- tasking-decompose:fingerprint=3699fb1cfb80dd9035fa908f09d4099770f4025a7ef66e8a143e14ac1d04d6d3:index=3 -->
