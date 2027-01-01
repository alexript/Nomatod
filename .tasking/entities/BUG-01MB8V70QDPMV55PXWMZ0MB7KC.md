---
schema: 1
id: BUG-01MB8V70QDPMV55PXWMZ0MB7KC
kind: bug
title: Исправить стартовый гул и замедленное воспроизведение в syringa-audio-editor
priority: 30
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
result: |-
    Исправлено, коммит ded7635 (`Fix editor audition lifetime and transport timing`). Файлы: `crates/syringa-audio-editor/src/lib.rs`, `AGENTS.md`.

    Корневые причины: `EditorApp::new` безусловно вызывал `play_test_note`, который запускал native FM note без stop. Обычные audition и inspector live preview записывали `last_note`, но никогда не завершали её; SFX имел отдельный таймер, а остальные ноты нет.

    Исправления:
    - Startup использует только `render_offline_preview(8192)` для валидации и начального Spectrogram. Никакой native note при запуске.
    - Единый `start_native_audition(patch, frequency, velocity, duration_seconds)`: останавливает и удаляет предыдущие audition/SFX voices, запускает новую ноту и помещает её в конечный таймер (обычные/inspector 0.75 s, SFX — своя duration, clamp 0.05..2 s). `update_sfx_note_timers` по-прежнему вызывает `stop_fm` на expiry. Повторные запуски не накапливают голоса.
    - Тест `native_audition_is_silent_at_startup_bounded_and_expires`: после new нет last/active notes, два запуска оставляют один, после 1.0 s список пуст.
    - Тест `native_transport_clock_matches_wall_time_without_underrun`: 1.2 s реального воспроизведения, played = rendered - (native queued + pending); допуск к wall 0.15 s, 0 underrun и stream errors. На текущем ПК оба native теста прошли.
    - AGENTS документирует startup silence, ограниченный audition lifecycle и transport clock проверку.

    Проверки: release `--scenario-smoke` OK (8 tracks/8 patches, max 8 voices, SFX over music, экспорт); реальный `--window-smoke` OK (24 vector text frames/4 panels, native_audio=true, test note peak 0.231). `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace -- --test-threads=1` зелёные: 541 passed, 0 failed, 1 ignored. LF/git diff check и git status чистые.
created_at: 2027-01-01T14:42:12.3336513Z
updated_at: 2027-01-01T15:15:37.2585033Z
completed_at: 2027-01-01T15:15:37.2585033Z
reopened_at: null
deleted_at: null
---

Пользователь сообщает: при запуске редактора сразу слышен непрошенный гул примерно 440 Гц, а воспроизведение композиции сильно тормозит. Дополнительно: любая интерактивно запущенная нота (не только в составе секвенции) имеет бесконечный sustain, звуки накладываются и продолжают звучать бесконечно. Проверить начальное состояние транспорта/audition, note-on/note-off по клавишам и геймпаду, ADSR sustain/release, лимит и stealing голосов; отдельно измерить tick_live/advance_frames, queue pacing и соответствие sample rate/tempo. Использовать native capture и существующие editor smokes. Критерий: при запуске без ввода тишина; каждая интерактивная нота завершается по release или предсказуемому timeout, не накапливаясь; запуск/пауза не создают паразитных голосов; композиция играет с корректной скоростью без underrun. Повторяемые тесты/нативный сценарий и workspace проверки зелёные. Не запускать параллельные GPU/audio stress процессы.
