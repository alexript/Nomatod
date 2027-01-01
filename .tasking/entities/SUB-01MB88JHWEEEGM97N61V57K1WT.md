---
schema: 1
id: SUB-01MB88JHWEEEGM97N61V57K1WT
kind: subtask
title: Обновить after-fix audio-stutter smoke и провести нативную приёмку
priority: 40
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
depends_on:
    - SUB-01MB88JHWEEEGM97N61QNTT5SG
result: |-
    Выполнено, коммит 1319090 (`Add after-fix native audio continuity smoke`). Файлы этой части: `crates/nomatod/src/{application_audio.rs,audio_stutter_diagnostic.rs,audio_stutter_smoke.rs}`, `AGENTS.md`. Связанные части ранее зафиксированы bf53b64, 9cbeaf0, f80de79; ядро — 5bb8211, 8bb2b3a, 0f4b5d4, 3b01113.

    After-smoke переписан на реальный production `ApplicationAudio` (без зеркалирования игрового pump), с diagnostics `native_output`/`native_output_mut`. Старый `audio_stutter_diagnostic` сохранён как pre-fix архив и его тесты зелёные. `stutter-before` не перезаписывается. Новый smoke пишет только `target/audio-diagnostics/stutter-after/`: `native_application_after.wav`, `native_application_after_spectrogram.{svg,png}`, `native_sfx_440_after.wav`, `native_sfx_440_after_spectrogram.{svg,png}`, `stutter_after_metrics.json`.

    Выбранные параметры native: Qualcomm Aqstic 48000 Hz/2ch, requested OS buffer=512 frames, selected Fixed=512; PCM capacity=131072 interleaved samples, command=1024, prebuffer=7200 frames/150 ms, target=9600 frames/200 ms, max pump=2400 frames/50 ms. Production capture 4.06 s с stops 40/60/80/100 ms и role-specific SFX: captured peak 0.40008, mean queue 18849.3/19200 samples, PCM underrun samples/chunks=0, rebuffer=0, metrics underrun=0, pump QueueFull=0, tap dropped=0, stream errors=0, callback budget overruns=0. OS callbacks 412, mean 481.398 frames/10.029 ms (range 480..1056).

    Native SFX `FmPatch::simple()` 440 Hz через тот же AudioOutput: L/R FFT=440.00494 Hz, captured 59616 frames, peak 0.0904; caller start alloc/dealloc=0. Release 8-voice MusicDirector Level(1) + delay/reverb/distortion, 512 блоков по 480 frames/10 ms: mean=6.3543% budget, p99=12.011% (<50%), alloc=0/dealloc=0.

    CPU continuity (из f80de79, записано в JSON): 20 s steady 60 FPS и changing 60/30/144/60 — diff=0, underrun=0, dropped_lag=0; jitter ±5 ms + stalls 40–120 ms — diff=0, underrun=0, dropped_lag=3; long stall 450 ms — diff=0, один rebuffer, 960 missing samples, max left step=0.1258767, 0 repeat/ClearPcm/QueueFull; pause/resume diff=0. ApplicationAudio Silent pump после warmup: 0 alloc/dealloc.

    Обновлены старые проверки: `application_audio::streaming_advances_music_at_native_sample_rate` и `application::menu_audio_advances_without_gameplay` теперь проверяют >=200 ms watermark и 0 push errors для native / точный sample_rate для Silent; `application::gameplay_events_produce_finite_audio_and_pause_resume` дополнительно требует ровно один SFX trigger на выстрел. Старые pre-fix diagnostic tests остаются намеренно на исторической модели.

    Проверки: `cargo fmt --all -- --check` OK; `cargo clippy --workspace --all-targets -- -D warnings` OK; `cargo test --workspace -- --test-threads=1` exit 0, 537 passed, 0 failed, 1 ignored. Release `--audio-smoke` OK (music+SFX/volume/mute/pause/resume, stream_errors=0), `--audio-stutter-smoke` OK, `--game-smoke` OK (2 fixed ticks, pause/resume no catch-up). Editor release `--scenario-smoke` OK (8 tracks/8 patches, max 8 voices, SFX over music, WAV/SVG/PNG), настоящий `--window-smoke` OK (24 vector text frames/4 panels, native_audio=true).

    Обе after PNG прочитаны визуально: music spectrogram сохраняет непрерывный спектр без вертикальных полос нулевого провала на стопах; SFX имеет непрерывную полосу 440 Гц. LF всех изменённых файлов и `git diff --check` OK; git status после коммита чистый; generated diagnostics остались вне git.
created_at: 2027-01-01T09:16:27.406859Z
updated_at: 2027-01-01T10:59:18.0688996Z
completed_at: 2027-01-01T10:59:18.0688996Z
reopened_at: null
deleted_at: null
---

Финальная часть исходной SUB-01MB73ENJC87KTY2SR717601NG. Обновить `audio_stutter_smoke.rs`/диагностику: историческая before-модель сохраняется, новый smoke использует реальный production ApplicationAudio/pump, пишет только `target/audio-diagnostics/stutter-after/`, измеряет native PCM underrun на штатной петле и stops 40–100 ms с целью/проверкой 0, проверяет native SFX pitch ~440 Hz, сохраняет WAV/SVG/PNG и `stutter_after_metrics.json` со сравнением before/after и release mean/p99 callback budget для 8 voices+effects (<50%). Не затирать stutter-before. Обновить AGENTS.md про game watermark и after-path. Прогнать последовательно, CARGO_BUILD_JOBS<=2 и без параллельных процессов: fmt; clippy workspace -D warnings; cargo test --workspace; release --audio-smoke, --audio-stutter-smoke, --game-smoke; editor --scenario-smoke и --window-smoke если доступно. Прочитать минимум два after PNG через Read и проверить отсутствие dropout-полос. Проверить LF/git status. В result полные параметры, CPU scenarios/diff/dropped_lag, native device buffer requested/factual, pitch, underrun, performance mean/p99, alloc/dealloc, paths, обновлённые старые tests и passed counts. Не закрывать при невыполненных проверках.

<!-- tasking-decompose:fingerprint=3da1ecf874d4de1e14960c059aa47513f14946eb9dad97b08357a959a59d773e:index=3 -->
