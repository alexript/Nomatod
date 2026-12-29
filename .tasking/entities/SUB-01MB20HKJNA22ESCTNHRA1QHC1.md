---
schema: 1
id: SUB-01MB20HKJNA22ESCTNHRA1QHC1
kind: subtask
title: Добавить профили пластики операторов и animation smoke
priority: 20
parent: TSK-01MB1KNECBR8KAZD4EY85B1S6P
depends_on:
    - SUB-01MB20HKJNA22ESCTNHPA6AKSB
result: 'Добавлены OperatorAnimationProfile для Precise/Graceful/Heavy/Aggressive/Mechanical/Balanced с разными idle/run ticks, amplitude, posture lean, recoil и secondary delay. CharacterAnimation строит разные vector rigs и управляет Idle/Run/Jump/Attack/Hit/Landing из CharacterVisualState, включая Takeoff/Attack/Hit/Land events. Добавлены 3 unit-теста: шесть distinct profiles+valid meshes, game-state events, deterministic sequence. --animation-smoke отрисовал шесть rigs на 60 presents с state sequence; результат: Animation smoke passed: six vector rigs, run/jump/attack/hit, 12 events. Всего 130 unit-тестов, Clippy/fmt зелёные.'
created_at: 2026-12-29T23:00:41.1734587Z
updated_at: 2026-12-29T23:06:51.5748133Z
completed_at: 2026-12-29T23:06:51.5748133Z
reopened_at: null
deleted_at: null
---

Задать отличающиеся idle/run/jump/attack/hit параметры для Arden/Mira/Tessa/Jae/Ivo/Rin по дизайну операторов и визуальному своду. Связать с игровым состоянием, добавить --animation-smoke с шестью профилями и vector rendering без sprite sheets.

<!-- tasking-decompose:fingerprint=3f4f939114be6d9f8730d265ead3ce4c89db06f45350b418dab5f1c532a218f3:index=1 -->
