---
schema: 1
id: SUB-01MB1Y5HASTX4GTNE8XG4A25FT
kind: subtask
title: Реализовать sample-accurate секвенсор и compiled tracks
priority: 10
parent: TSK-01MB1KYANK394BC8DGQX1DJC9S
depends_on:
    - SUB-01MB1Y5HASTX4GTNE8XEDH1P29
result: 'Добавлен Sequencer с sample-accurate integer tick offsets, FmSynth scheduling, ProgramChange/NoteOn/NoteOff/Marker/End, loops и switch_at_loop. Два Score slots и fixed [32] track indices позволяют подготовить переход без allocations/drop в render; active notes/programs имеют fixed [256]. Добавлены compiled::relay (2 tracks) и tundra (1 track) как Rust Note instructions. Добавлены 3 unit-теста: exact 6000/96000 sample offsets, два loops без drift, смена tempo 120→140 и loop 96000/72000 на границе. --sequencer-smoke прошёл: compiled tracks, two loops, exact transition, no drift. Всего 94 unit-теста, Clippy/fmt зелёные.'
created_at: 2026-12-29T22:19:08.5057281Z
updated_at: 2026-12-29T22:27:00.3285045Z
completed_at: 2026-12-29T22:27:00.3285045Z
reopened_at: null
deleted_at: null
---

Воспроизводить инструкции на точных sample offsets через FmSynth, поддерживать loop и switch на границе такта/цикла без накопления drift. Добавить скомпилированные Rust-инструкции двух треков и smoke запуска/цикла/перехода без внешних аудиофайлов.

<!-- tasking-decompose:fingerprint=dfacf0a187abbf43271cde9e34bcf0c0bf8316f426b5da6e3bec46a55c16846a:index=1 -->
