---
schema: 1
id: SUB-01MB1Y5HASTX4GTNE8XEDH1P29
kind: subtask
title: Реализовать формат партитуры и валидацию инструкций
priority: 10
parent: TSK-01MB1KYANK394BC8DGQX1DJC9S
result: 'Добавлены audio::Score/Track/Note, TimedInstruction, MusicInstruction ProgramChange/NoteOn/NoteOff/Marker/End и ScoreError. Track::from_notes компилирует durations в NoteOn/NoteOff, сортирует tick с NoteOff перед NoteOn на границе. Score::validate проверяет BPM/ticks/loop, channels, ordering, loop bounds, channel refs, frequency/velocity, overlaps, dangling NoteOff и незакрытые ноты с точными путями. Добавлены 4 unit-теста: compiled ordering, overlap/back-to-back, invalid tempo/frequency/velocity/loop, unsorted/dangling. Пройдены fmt, Clippy -D warnings и cargo test --workspace (91 passed).'
created_at: 2026-12-29T22:19:08.5057281Z
updated_at: 2026-12-29T22:21:42.0992612Z
completed_at: 2026-12-29T22:21:42.0992612Z
reopened_at: null
deleted_at: null
---

Добавить Score/Track/Note/Program, tempo и durations в tick, NoteOn/NoteOff/ProgramChange/Marker/End, ссылки дорожек на тембры и ошибки с путями. Проверять ordering, пересечения нот, loop length и валидность частот/velocity unit-тестами.

<!-- tasking-decompose:fingerprint=dfacf0a187abbf43271cde9e34bcf0c0bf8316f426b5da6e3bec46a55c16846a:index=0 -->
