---
schema: 1
id: SUB-01MB1WPFG6QBRSNSB1W3JWY056
kind: subtask
title: Реализовать стерео-микшер с фиксированными голосами
priority: 10
parent: TSK-01MB1KY9NCHHG38BZS0TSW0NC8
result: 'Добавлен audio::StereoMixer с preallocated Voice slots, VoiceSpec/Id/Kind, music/SFX volumes, mute, start/stop и deterministic oldest music voice stealing для SFX. mix заполняет caller buffer без аллокаций, выполняет stereo pan, sample-rate phase increment, fade-in/out, finite/clamp и silent underrun counter. Добавлены 5 unit-тестов: pan, одинаковая phase при разном chunking и полный период за секунду, stealing, mute/stop/no clipping, underrun. Допущение фазового теста 0.01 учитывает f32 accumulation. Пройдены fmt, Clippy -D warnings и cargo test --workspace (75 passed).'
created_at: 2026-12-29T21:53:26.5343968Z
updated_at: 2026-12-29T21:57:20.6740201Z
completed_at: 2026-12-29T21:57:20.6740201Z
reopened_at: null
deleted_at: null
---

Добавить StereoMixer с preallocated music/SFX voices, громкостью/mute, fade-in/out против щелчков, sample-rate независимым phase increment, обработкой underrun и отсутствием аллокаций в mix. Покрыть тестами стерео, частоты дискретизации, voice stealing и независимость игрового темпа.

<!-- tasking-decompose:fingerprint=c36ede2aa69c00a96fd4820a3cce34308f185f0f7fac8bed5f87223f26ca5fae:index=0 -->
