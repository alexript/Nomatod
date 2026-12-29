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
created_at: 2026-12-29T20:33:09.1210082Z
updated_at: 2026-12-29T20:33:09.1210082Z
completed_at: null
reopened_at: null
deleted_at: null
---

Связать FixedClock с run_window и Game API: update перед render, render с interpolation, пауза при потере фокуса/suspend и сброс elapsed при возврате. Добавить пользовательский smoke, подтверждающий фиксированные тики и отсутствие наверстывания после паузы.

<!-- tasking-decompose:fingerprint=f79985a228cc4835a6385e36a6673f811fbefcfd752f2574bd4dfda48706c925:index=2 -->
