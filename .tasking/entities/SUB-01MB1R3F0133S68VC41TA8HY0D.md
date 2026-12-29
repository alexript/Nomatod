---
schema: 1
id: SUB-01MB1R3F0133S68VC41TA8HY0D
kind: subtask
title: Реализовать FixedClock и детерминированное время
priority: 10
parent: TSK-01MB1KND7H441HQN6FCDP0BSR9
result: 'Добавлен syringa_p::time с Tick, FixedClockConfig, FixedClock, FrameTiming и ClockError. FixedClock использует Duration accumulator, целочисленный Tick, fixed_step 1/60 по умолчанию, max_frame_time и max_steps_per_frame; избыточный лаг отбрасывается с dropped_lag. Реализованы interpolation и set_paused, очищающий аккумулятор при смене паузы. Добавлены 5 unit-тестов: равенство 100 тиков за секунду при 60 и 10 FPS, дробная интерполяция, clamp/drop лага, отсутствие catch-up после 60-секундной паузы, невалидные нулевые параметры. Пройдены cargo fmt, Clippy -D warnings и cargo test --workspace (5 passed).'
created_at: 2026-12-29T20:33:09.1210082Z
updated_at: 2026-12-29T20:35:39.1686221Z
completed_at: 2026-12-29T20:35:39.1686221Z
reopened_at: null
deleted_at: null
---

Добавить Tick, FixedClock с accumulator, fixed_step, max_frame_time и max_steps_per_frame, интерполяцию, отбрасывание лага и pause/resume с очисткой аккумулятора. Unit-тесты должны проверять независимость от FPS, ограничение шагов и длительную паузу без скачка.

<!-- tasking-decompose:fingerprint=f79985a228cc4835a6385e36a6673f811fbefcfd752f2574bd4dfda48706c925:index=0 -->
