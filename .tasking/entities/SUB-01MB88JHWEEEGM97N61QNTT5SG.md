---
schema: 1
id: SUB-01MB88JHWEEEGM97N61QNTT5SG
kind: subtask
title: Добавить детерминированные continuity, pause и performance проверки игры
priority: 40
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
depends_on:
    - SUB-01MB88JHWEEEGM97N61NAECMCT
created_at: 2027-01-01T09:16:27.406859Z
updated_at: 2027-01-01T09:16:27.406859Z
completed_at: null
reopened_at: null
deleted_at: null
---

Часть исходной SUB-01MB73ENJC87KTY2SR717601NG. Добавить CPU-only модуль тестов в nomatod без новых GPU/device tests. Использовать настоящие MusicDirector/Sequencer, FixedClock, production `plan_watermark_pump_frames`, реальные HeapRb и `PcmStreamControl`. Модель >=15–20 s: 60 FPS, смены 30/144 FPS, jitter ±5 ms, stalls 40/60/80/100/120 ms включая dropped_lag. После initial prebuffer: 0 underrun, 0 repeats/QueueFull, строгий max abs diff <1e-4 против независимого continuous reference. Long stall 450 ms: один rebuffer, нет ClearPcm/QueueFull/repeat, продолжение с точного места и fade без щелчка. Pause/resume модель сохраняет следующий сэмпл. Проверить production pump steady-state 0 allocations через существующий performance allocator; при необходимости добавить только DEALLOCATIONS/deallocation_count в существующий global allocator. 8 voices+effects: debug тест без жёсткого flaky порога, release измеримый mean/p99 отложить в следующую smoke-задачу. Проверки: cargo fmt; cargo test -p nomatod --lib; cargo test -p syringa-p. В result дать сценарии, dropped_lag, diff, alloc numbers. Не запускать длительные real-time стресс-тесты.

<!-- tasking-decompose:fingerprint=3da1ecf874d4de1e14960c059aa47513f14946eb9dad97b08357a959a59d773e:index=2 -->
