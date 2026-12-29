---
schema: 1
id: SUB-01MB1XDMNK4D6121YPW152R2BF
kind: subtask
title: Добавить полифонический FmSynth и интеграцию с аудио
priority: 10
parent: TSK-01MB1KYA4D0JZCETCQG5AAKS0V
depends_on:
    - SUB-01MB1XDMNK4D6121YPVY2MNJ69
created_at: 2026-12-29T22:06:05.4911631Z
updated_at: 2026-12-29T22:06:05.4911631Z
completed_at: null
reopened_at: null
deleted_at: null
---

Реализовать fixed-voice FmSynth с note_on/note_off, voice allocation/stealing, preallocated buffers и render без игровых зависимостей. Связать с audio mixer/output, добавить разнообразные factory patches и реальный FM smoke с защитой от клиппинга.

<!-- tasking-decompose:fingerprint=d22ead9007c00ad7b6beea44f0146006b64fb1435fa1f76687623a90c14e386f:index=1 -->
