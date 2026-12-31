---
schema: 1
id: TSK-01MB1KYB4P8NC59EZ9RT8V67JK
kind: task
title: Добавить delay, reverb и distortion
priority: 20
parent: STO-01MB1KJWQX4YB0F0VQQE5HGMCJ
depends_on:
    - TSK-01MB1KY9NCHHG38BZS0TSW0NC8
    - TSK-01MB1KYA4D0JZCETCQG5AAKS0V
related_to:
    - TSK-01MB5QY0P5W2R8CQ8C3YJMMQMP
    - TSK-01MB5QZC6ZBYD2CXS30DZVX4YH
result: 'Realtime delay, reverb и distortion реализованы и интегрированы двумя коммитами. `6ef58fd` добавляет предвыделенные DSP-буферы, sanitization, ограниченный feedback, bypass, Music/Sfx sends и профили. `11d0221` разделяет mixer на шины, направляет FM в Music, применяет эффекты в AudioOutput callback без новых аллокаций и добавляет realtime-команды. `--audio-effects-smoke` подтверждает различимые эффекты, chunk-invariance, bounded finite output, работу Music+FM/SFX и реальный audio device; прежние audio/FM smoke прошли. Все критерии выполнены: fmt, Clippy `-D warnings`, 210 тестов, три аудио smoke.'
created_at: 2026-12-29T19:20:27.0308382Z
updated_at: 2026-12-31T09:48:58.0709504Z
completed_at: 2026-12-30T01:58:14.8729432Z
reopened_at: null
deleted_at: null
---

Реализовать три базовых эффекта реального времени с параметрами, шинами отправки, ограничением обратной связи и байпасом; предусмотреть экономичные алгоритмы и профилирование. Критерий: каждый эффект слышно отличить, можно применять к музыке/SFX и отключать, выход остаётся ограниченным и свободным от NaN.
