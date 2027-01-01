---
schema: 1
id: SUB-01MB88JHWEEEGM97N61QNTT5SG
kind: subtask
title: Добавить детерминированные continuity, pause и performance проверки игры
priority: 40
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
depends_on:
    - SUB-01MB88JHWEEEGM97N61NAECMCT
result: |-
    Выполнено, коммит f80de79 (`Verify game audio continuity and pump allocations`).

    Файлы: новые `crates/nomatod/src/audio_output_continuity_tests.rs`, `crates/nomatod/tests/audio_pump_allocations.rs`; изменены `crates/nomatod/src/{application_audio.rs,lib.rs,main.rs,performance.rs}`, `crates/nomatod/Cargo.toml`, `Cargo.lock` (только прямое использование уже существующего workspace ringbuf 0.4.8, новых внешних пакетов нет).

    CPU-модель использует настоящие MusicDirector Level(1), FixedClock, HeapRb 131072 samples, production `plan_watermark_pump_frames`, PcmStreamControl/PcmFade, 48 kHz stereo, prebuffer 150 ms, target 200 ms, max pump 50 ms, OS model 10 ms. Независимый MusicDirector рендерит эталон по одному mono frame на interleaved frame; сравниваются оба канала каждого реально извлечённого блока.

    Результаты 20 s на сценарий:
    - steady 60 FPS: played 1915200 interleaved samples, max diff 0, underrun 0, rebuffer 0, QueueFull 0, dropped_lag 0.
    - 60 -> 30 -> 144 -> 60 FPS: played 1915200, diff 0, underrun/rebuffer/QueueFull 0, dropped_lag 0.
    - jitter ±5 ms и stalls 40/60/80/100/120 ms: played 1914240, diff 0, underrun/rebuffer/QueueFull 0, dropped_lag=3; отброшенный simulation lag не пропускает музыкальные сэмплы, поскольку pump зависит от дефицита кольца, а не от числа fixed updates.
    - long stall 450 ms: ровно 1 rebuffer, 960 underrun samples (10 ms stereo), QueueFull 0, max diff 0 (без повторов/пропусков), max left step после fade 0.1258767 < 0.35, dropped_lag=1, streaming восстановлен. ClearPcm в модели не вызывается.
    - pause/resume: ring occupied сохраняется, следующий блок продолжает эталон, diff=0, underrun=0, rebuffer=0.

    Добавлен публичный `ApplicationAudio::new_silent` для детерминированного offline пути без открытия устройства; native `new` использует общий `with_backend`. Существующий performance allocator теперь доступен из lib и main без дублирования global allocator; добавлены только DEALLOCATIONS/deallocation_count. Отдельный integration-binary исключает влияние других тестов: после 120 warmup и 600 production `ApplicationAudio::step` -> 0 allocations и 0 deallocations. MusicDirector использует 8-голосный sequencer; существующий syringa-p callback test с 8 slots + effects продолжает подтверждать 0 alloc/dealloc, без flaky debug time threshold.

    Проверки: fmt OK; `cargo clippy --workspace --all-targets -- -D warnings` OK; `cargo test -p nomatod --lib -- --test-threads=1` 251 passed; `cargo test -p syringa-p -- --test-threads=1` 206 passed; `cargo test --workspace -- --test-threads=1` exit 0, 537 passed, 0 failed, 1 ignored. `git diff --check`, LF всех новых/изменённых .rs и git status после коммита чистые. Real-time стресс и устройство не запускались.
created_at: 2027-01-01T09:16:27.406859Z
updated_at: 2027-01-01T10:28:47.1789961Z
completed_at: 2027-01-01T10:28:47.1789961Z
reopened_at: null
deleted_at: null
---

Часть исходной SUB-01MB73ENJC87KTY2SR717601NG. Добавить CPU-only модуль тестов в nomatod без новых GPU/device tests. Использовать настоящие MusicDirector/Sequencer, FixedClock, production `plan_watermark_pump_frames`, реальные HeapRb и `PcmStreamControl`. Модель >=15–20 s: 60 FPS, смены 30/144 FPS, jitter ±5 ms, stalls 40/60/80/100/120 ms включая dropped_lag. После initial prebuffer: 0 underrun, 0 repeats/QueueFull, строгий max abs diff <1e-4 против независимого continuous reference. Long stall 450 ms: один rebuffer, нет ClearPcm/QueueFull/repeat, продолжение с точного места и fade без щелчка. Pause/resume модель сохраняет следующий сэмпл. Проверить production pump steady-state 0 allocations через существующий performance allocator; при необходимости добавить только DEALLOCATIONS/deallocation_count в существующий global allocator. 8 voices+effects: debug тест без жёсткого flaky порога, release измеримый mean/p99 отложить в следующую smoke-задачу. Проверки: cargo fmt; cargo test -p nomatod --lib; cargo test -p syringa-p. В result дать сценарии, dropped_lag, diff, alloc numbers. Не запускать длительные real-time стресс-тесты.

<!-- tasking-decompose:fingerprint=3da1ecf874d4de1e14960c059aa47513f14946eb9dad97b08357a959a59d773e:index=2 -->
