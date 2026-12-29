---
schema: 1
id: SUB-01MB1R3F0133S68VC41TA8HY0D
kind: subtask
title: Реализовать FixedClock и детерминированное время
priority: 10
parent: TSK-01MB1KND7H441HQN6FCDP0BSR9
created_at: 2026-12-29T20:33:09.1210082Z
updated_at: 2026-12-29T20:33:09.1210082Z
completed_at: null
reopened_at: null
deleted_at: null
---

Добавить Tick, FixedClock с accumulator, fixed_step, max_frame_time и max_steps_per_frame, интерполяцию, отбрасывание лага и pause/resume с очисткой аккумулятора. Unit-тесты должны проверять независимость от FPS, ограничение шагов и длительную паузу без скачка.

<!-- tasking-decompose:fingerprint=f79985a228cc4835a6385e36a6673f811fbefcfd752f2574bd4dfda48706c925:index=0 -->
