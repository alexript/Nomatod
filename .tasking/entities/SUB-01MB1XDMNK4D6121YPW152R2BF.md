---
schema: 1
id: SUB-01MB1XDMNK4D6121YPW152R2BF
kind: subtask
title: Добавить полифонический FmSynth и интеграцию с аудио
priority: 10
parent: TSK-01MB1KYA4D0JZCETCQG5AAKS0V
depends_on:
    - SUB-01MB1XDMNK4D6121YPVY2MNJ69
result: 'Добавлены FmSynth с fixed FmSlot polyphony, FmNoteId, note_on_with_id/note_off, oldest voice stealing, deterministic render/mix_into без аллокаций, FmPreset и factory FmPatch::bass/bell/lead. AudioOutput поддерживает компактные StartFm/StopFm команды с FmPreset, FmSynth в callback и FM mix без больших enum variants/Box. Добавлены 4 unit-теста: allocation/stealing, deterministic finite samples, polyphonic release, различие factory timbres. --fm-smoke проверяет offline chunking/release и реальные bass/bell/lead с pause/resume: FM smoke passed. Обычный audio smoke повторно прошёл. Всего 87 unit-тестов, Clippy/fmt зелёные.'
created_at: 2026-12-29T22:06:05.4911631Z
updated_at: 2026-12-29T22:17:39.6263112Z
completed_at: 2026-12-29T22:17:39.6263112Z
reopened_at: null
deleted_at: null
---

Реализовать fixed-voice FmSynth с note_on/note_off, voice allocation/stealing, preallocated buffers и render без игровых зависимостей. Связать с audio mixer/output, добавить разнообразные factory patches и реальный FM smoke с защитой от клиппинга.

<!-- tasking-decompose:fingerprint=d22ead9007c00ad7b6beea44f0146006b64fb1435fa1f76687623a90c14e386f:index=1 -->
