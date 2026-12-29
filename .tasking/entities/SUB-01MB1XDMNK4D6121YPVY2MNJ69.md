---
schema: 1
id: SUB-01MB1XDMNK4D6121YPVY2MNJ69
kind: subtask
title: Реализовать FM операторы, огибающие и алгоритмы
priority: 10
parent: TSK-01MB1KYA4D0JZCETCQG5AAKS0V
result: 'Добавлен audio::fm с Adsr/Envelope/EnvelopeStage, FmOperator, FmPatch, FmAlgorithm Cascade/Parallel/Split/Matrix и FmVoice. Четыре оператора имеют ratio/detune/level/feedback/ADSR; routing использует modulation matrix и carrier weights, Matrix позволяет собственные схемы. FmVoice::next_sample вычисляет reverse operator chain, velocity^2, release/note_off, finite/clamp и не выделяет память. Добавлены 6 unit-тестов: ADSR stages, deterministic clone samples, различие Cascade/Parallel, velocity energy, NaN/Inf protection, release to idle. Пройдены fmt, Clippy -D warnings и cargo test --workspace (83 passed).'
created_at: 2026-12-29T22:06:05.4911631Z
updated_at: 2026-12-29T22:09:39.2430038Z
completed_at: 2026-12-29T22:09:39.2430038Z
reopened_at: null
deleted_at: null
---

Добавить оригинальный 4-operator FmPatch, ADSR, frequency ratio/detune, velocity, modulation matrix и несколько routing algorithms, отличные от копии YM2608. Реализовать deterministic FmVoice::next_sample и unit-тесты огибающих/тембров/finite output.

<!-- tasking-decompose:fingerprint=d22ead9007c00ad7b6beea44f0146006b64fb1435fa1f76687623a90c14e386f:index=0 -->
