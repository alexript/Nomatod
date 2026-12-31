---
schema: 1
id: TSK-01MB1KYA4D0JZCETCQG5AAKS0V
kind: task
title: Разработать собственный FM-синтезатор реального времени
priority: 10
parent: STO-01MB1KJWQX4YB0F0VQQE5HGMCJ
depends_on:
    - TSK-01MB1KNCD0V4R75BZW6XQCXEGD
related_to:
    - TSK-01MB5QZC6ZBYD2CXS30DZVX4YH
result: 'Собственный FM-синтезатор реализован двумя подзадачами. Коммиты: 37001ef (4 operators, ADSR, ratio/detune/feedback, Cascade/Parallel/Split/Matrix, deterministic FmVoice) и af85cb6 (fixed-voice FmSynth, presets bass/bell/lead, compact AudioOutput FM commands и smoke). Публичный API находится в syringa-p и не зависит от Nomatod. Десять новых unit-тестов покрывают огибающие, тембры, velocity, голоса, stealing, release, deterministic output и NaN/clipping. Реальный FM smoke с тремя тембрами и обычный audio smoke прошли; все 87 тестов workspace зелёные.'
created_at: 2026-12-29T19:20:25.9974782Z
updated_at: 2026-12-31T09:48:56.0411716Z
completed_at: 2026-12-29T22:17:39.6263112Z
reopened_at: null
deleted_at: null
---

Реализовать оригинальный набор операторов, огибающих, алгоритмов модуляции, частот, velocity и голосов, вдохновлённый классическими FM-чипами, но не копирующий YM2608. Добавить детерминированные unit-тесты и защиту от нечисловых значений/клиппинга. Критерий: синтез даёт разнообразные устойчивые тембры в реальном времени и работает как публичная часть syringa-p без игровых зависимостей.
