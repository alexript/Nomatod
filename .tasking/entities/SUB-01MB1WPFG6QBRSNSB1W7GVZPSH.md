---
schema: 1
id: SUB-01MB1WPFG6QBRSNSB1W7GVZPSH
kind: subtask
title: Добавить cpal аудиопоток и lock-free команды
priority: 10
parent: TSK-01MB1KY9NCHHG38BZS0TSW0NC8
depends_on:
    - SUB-01MB1WPFG6QBRSNSB1W3JWY056
result: 'Добавлены cpal 0.16 и ringbuf 0.4.8, AudioOutput/AudioStreamInfo/AudioError и start_voice_with_id в StereoMixer. Default output device/config поддерживает f32/i16/u16 через generic build_stream. Callback потребляет preallocated HeapRb SPSC commands и использует fixed 8192-sample scratch для конверсии без аллокаций/блокировок. Реализованы start/stop/volume/mute, pause/resume, QueueFull и atomic stream_errors; ошибки возвращаются Result без panic. Добавлены 2 unit-теста: применение start/stop команд к mixer и bounded integer conversion. Пройдены fmt, Clippy -D warnings и cargo test --workspace (77 passed).'
created_at: 2026-12-29T21:53:26.5343968Z
updated_at: 2026-12-29T22:02:56.867933Z
completed_at: 2026-12-29T22:02:56.867933Z
reopened_at: null
deleted_at: null
---

Подключить cpal на Windows/Linux/macOS, f32/i16/u16 output, заранее выделенную SPSC ring buffer очередь без блокировок/аллокаций в callback, pause/resume и диагностику устройства/потока. Ошибки аудио не должны завершать игровой цикл.

<!-- tasking-decompose:fingerprint=c36ede2aa69c00a96fd4820a3cce34308f185f0f7fac8bed5f87223f26ca5fae:index=1 -->
