---
schema: 1
id: TSK-01MB5QZE5YR4P0H7SGSWZAGS97
kind: task
title: Проверить производительность и баланс 4–8 музыкальных голосов с эффектами
priority: 30
parent: STO-01MB5QWNEATYJS8FV7D3P4CMNZ
depends_on:
    - TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
    - TSK-01MB5QZC6ZBYD2CXS30DZVX4YH
    - TSK-01MB5QZD6F39E2YQS9WTZEY4PA
result: |-
    Выполнено, коммиты b3a0faa (`Balance polyphonic FM headroom and performance`) и df9525c (`Run polyphony performance smoke in CI`).

    Файлы: `crates/syringa-p/src/audio/synth.rs`, `crates/syringa-p/assets/patches/{bass.json,synth_bass.json}`, `crates/nomatod/src/{audio_performance_smoke.rs,settings.rs}`, `crates/syringa-audio-editor/src/live_engine.rs`, `AGENTS.md`, `.github/workflows/ci.yml`.

    Реализация и найденные дефекты:
    - Исходный `1/sqrt(slots)` при 8 полных голосах давал 23895 clipped samples. FmSynth теперь нормализует по фактически активным голосам: 1/sqrt(active) при 1–4 и 1/active при 5+, с плавной 10 ms gain ramp во всех mono/stereo/interleaved режимах. Это сохраняет одиночный SFX=1.0 и даёт 8 voices=0.125 без зависимости от размера выделенного пула.
    - Стартовые Music/SFX volume снижены 0.8/0.9 -> 0.7/0.75. Для выравнивания спектра Bass master 0.75->1.0; SynthBass master 0.7->1.0 и carriers 0.8/0.6 -> 1.0/0.8. Оба JSON presets синхронизированы с factory и проходят embedded validation.
    - `audio_performance_smoke` расширен до 8 разных полноценных FM patches (4 operators, ADSR, LFO, pan, per-voice sends) + 4 active SFX + delay/reverb/distortion на Music/SFX. Используются реальные GameSettings defaults. Добавлены 512-block release timing mean/p99 с порогом <50% бюджета 10 ms, 0 alloc/dealloc, pre-clamp peak/headroom, clipped count, FFT уровни каждой из 8 линий и экспорт эталона.
    - Финальный release: mean 11.0664%, p99 19.384% (оба <50%), allocations=0, deallocations=0; reference 96000 frames, peak 0.83330566, headroom 1.5839 dB, clipped=0. Уровни 110/165/220/277/330/440/554/660 Hz: -43.63/-34.24/-39.78/-36.38/-46.49/-38.61/-39.64/-37.31 dB; все выше допуска -50 dB, разброс около 12.25 dB, маскировки басом нет. PNG визуально проверен: устойчивые основные линии и гармоники без перегрузочного полного спектра.
    - Артефакты: `target/audio-diagnostics/performance/eight_voice_reference.wav`, `eight_voice_reference_spectrogram.svg`, `eight_voice_reference_spectrogram.png`, `audio_performance_report.json`.
    - Editor test `effects_parameters_bypass_and_volumes_change_live_audio`: абсолютные `diff > 1.0` заменены на `diff / ||reference|| > 0.001` для параметров и bypass, поскольку глобальный уровень намеренно изменился. Проверки по-прежнему требуют реальное влияние каждого параметра, плюс volume ratio/mute/bounded output.
    - CI Windows/macOS platform smoke теперь включает `cargo run -p nomatod --release -- --audio-performance-smoke`. Локальная release команда exit 0; фактический GitHub Actions run не запущен из-за ранее зафиксированных 401 credentials.

    Проверки после всех изменений: `cargo fmt --all -- --check` OK; `cargo clippy --workspace --all-targets -- -D warnings` OK; `cargo test --workspace -- --test-threads=1` exit 0, 537 passed, 0 failed, 1 ignored. Отдельно подтверждены SFX catalog coverage и factory/embedded preset equality. `git diff --check`/LF OK, git status чистый.
created_at: 2026-12-31T09:47:54.9420483Z
updated_at: 2027-01-01T12:44:04.3896842Z
completed_at: 2027-01-01T12:44:04.3896842Z
reopened_at: null
deleted_at: null
---

Убедиться, что синтез 8 полноценных FM-голосов (с несколькими операторами, LFO, посылами на delay/reverb/distortion) вместе с активными SFX укладывается в реальное время без риска underrun и без чрезмерной загрузки CPU. Настроить баланс громкости по умолчанию между дорожками и мастер-уровнем, headroom микшера под 8 голосов + SFX. Провести офлайн-замер времени рендера блока и записать эталонный многоголосный сигнал для проверки спектрограммы (все 8 линий читаются в спектре, нет маскировки басом/перегрузкой). Критерий: время рендера аудиоблока при 8 голосах + эффектах занимает устойчиво малую долю бюджета блока (зафиксировать порог в тесте, например <50% бюджета на целевом ПК и измерение на CI); пиковый уровень и спектрограмма тестового 8-голосного микса соответствуют ожидаемым без клиппинга.
