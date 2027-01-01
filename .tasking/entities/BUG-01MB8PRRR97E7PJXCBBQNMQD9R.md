---
schema: 1
id: BUG-01MB8PRRR97E7PJXCBBQNMQD9R
kind: bug
title: Устранить заикания музыки только в меню выбора оператора
priority: 30
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
result: |-
    Исправлено, коммит dd8ed0c (`Fix operator menu audio and rendering stalls`).

    Файлы: `Cargo.toml`, `AGENTS.md`, `crates/nomatod/src/{application.rs,application_audio.rs,audio_output_continuity_tests.rs,main.rs,operator_menu_smoke.rs}`, `crates/syringa-p/src/{app.rs,graphics.rs}`, `crates/syringa-p/src/audio/output.rs`, `crates/syringa-p/src/graphics/text.rs`.

    Подтверждённая причина: operator cards выполняли ttf outline каждого символа и повторную tessellation каждый кадр. До исправления 32 draw+tessellate занимали 5.887 s против 0.755 s у main menu (~184 ms/кадр). Дополнительно audio начинал проигрываться во время GPU/window init, а fixed-tick catch-up усиливал перегрузку.

    Исправления:
    - `VectorFont` имеет кэш glyph outlines через RefCell/BTreeMap, включая advance reuse.
    - `Frame::use_cached_mesh(Rc<VectorMesh>)` и `Renderer::render_mesh` пропускают tessellation для идентичной Scene. Nomatod кэширует menu mesh по командам/камере/effects и инвалидирует на изменениях. Production native проверка: 110–116 hits, 4–10 misses.
    - Dev profile: syringa-p opt-level=2, nomatod opt-level=1, debug assertions сохранены. Игровой FixedClock ограничен одним catch-up update на кадр, чтобы не было спирали перегрузки; музыкальный pump от этого не зависит.
    - Game native PCM: prebuffer 400 ms, target 500 ms при 48 kHz, capacity 131072 interleaved samples. Priming заполняет до фактического target. `AudioStreamOptions::start_paused` позволяет создать поток без воспроизведения; `ApplicationAudio::window_ready` запускает его на Created/Resumed. Priming разрешён только в ожидании первого окна, пользовательская пауза PCM не рендерит.
    - `pump_audio` вызывается и на fixed step, и перед render, поэтому тяжёлый кадр без fixed update не исчерпывает кольцо.
    - Новый `--operator-menu-smoke` использует настоящий run_game, изолированное сохранение и FocusWindow: main menu → level select → operator select, навигация, 120 presented frames. Печатает native underrun/rebuffer/budget/stream/pump и update/render timing. Команда добавлена в AGENTS.

    Результаты:
    - Debug native: 0 underrun samples, 0 rebuffer, 0 budget overruns, 0 stream/pump errors; update mean/max 1.59/5.00 ms, render mean/max 11.68/101.54 ms.
    - Release native: 0 underrun/rebuffer/errors; update mean/max 0.85/4.75 ms, render mean/max 4.69/16.01 ms.
    - Isolated cache test подтверждает 31/32 hits. Итоговая стоимость 32 кадров operators в этой проверке 0.855 s против 5.887 s до исправлений.
    - CPU continuity обновлён под 400/500 ms: steady/change/jitter diff=0, underrun=0; long stall увеличен до 650 ms, чтобы превышать target: ровно 1 rebuffer, 960 missing samples, diff=0, max step=0.0795; pause ring заполняется до target и сохраняет следующий сэмпл.
    - `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace -- --test-threads=1` зелёные: 539 passed, 0 failed, 1 ignored. LF/git diff check и git status чистые.
created_at: 2027-01-01T13:24:31.1136848Z
updated_at: 2027-01-01T15:01:09.6610219Z
completed_at: 2027-01-01T15:01:09.6610219Z
reopened_at: null
deleted_at: null
---

Пользователь после audio fixes сообщает: музыка стала успешной в целом, но в меню выбора оператора остаются заметные заикания, будто не хватает производительности; в других меню всё нормально. Нужно воспроизвести именно operator selection и измерить frame timing, vector draw/tessellation, ApplicationAudio pump, callback budget/underrun и voice/gain transitions. Сравнить с главным меню и другими экранами. Использовать новые debug screenshots для визуального состояния и native tap/спектрограммы для звука. Критерий: подтверждённая корневая причина устранена, выбор оператора не имеет underrun/провалов/щелчков при навигации, performance smoke/тесты и native Windows сценарий зелёные. Ресурсоёмкие проверки выполнять последовательно, CARGO_BUILD_JOBS<=2, без параллельных GPU device.
