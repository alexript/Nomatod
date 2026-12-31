---
schema: 1
id: SUB-01MB60F7K7HDHBXY39HAXRVW3A
kind: subtask
title: Реализовать lock-free tap-каналы, политику потерь и снимки состояния инструментов
priority: 40
parent: TSK-01MB5R8HCZ5AS80MZF1XR534G4
depends_on:
    - SUB-01MB60F7K7HDHBXY39H9P0AS9E
result: |-
    Реализован публичный модуль `syringa_p::audio::telemetry` (`crates/syringa-p/src/audio/telemetry.rs`, также реэкспортирован через `audio::*`) — lock-free сбор PCM и снимков состояния без зависимости от правил игры (коммит bae640b).

    - PCM tap с истинной политикой drop-oldest без единого мьютекса и аллокаций на producer-стороне:
      - Каждый сэмпл и его монотонный номер последовательности упакованы в одно атомарное слово `AtomicU64` (старшие 32 бита — тег последовательности, младшие 32 — биты `f32`). Producer не `Clone` (гарантия одного писателя): пишет слово в слот `seq & mask` через Relaxed-атомарный store и публикует `write_seq` через `store(Release)`. Consumer читает `write_seq` через `load(Acquire)` (гарантия happens-before — слот виден до продвижения курсора) и проверяет тег. Producer перезаписывает старейшие слоты безусловно (O(1), один atomic store на сэмпл) — звук никогда не останавливается и не блокируется при переполнении.
      - `signal_tap_channel(capacity)` возвращает `(SignalTapProducer, SignalTapConsumer)`. Producer методы `&self`: `push_sample`, `push_pcm` (моно/готовый интерливированный PCM), `push_stereo_block(left, right)` (интерливирование без выделений), `set_enabled`/`is_enabled`, `pushed_samples`. Consumer `drain(&mut Vec)` выдаёт самые свежие сэмплы в порядке записи и точно подсчитывает потерянные при перезаписи сэмплы (`lost_samples()`) и эпизоды переполнения (`overflow_events()`), плюс `pending_samples()`.
      - `SignalSource` (14 источников: `Master`, `MusicBus`, `SfxBus`, `FmMusicGroup`, `FmSfxGroup`, `EffectsInput`, `EffectsSends`, `DelaySend`, `DelayReturn`, `ReverbSend`, `ReverbReturn`, `DistortionSend`, `DistortionReturn`, `EffectOutput`). `SignalTapHub` предвыделяет 14 каналов с общим API `producer(source)`, `push_pcm`, `push_stereo_block` (для офлайн-блоков и живых буферов одинаково), `drain`, `set_source_enabled`/`set_all_enabled`, `lost_samples` (caller-сторона RefCell никогда не трогается из callback).

    - Снимки состояния без сэмплов (`Copy` + `Serialize`/`Deserialize`, `VoiceKind` получил serde-derive в mixer.rs):
      - `VoiceSnapshot`/`VoiceSlotSnapshot` (kind VoiceKind, active, releasing, age, priority, active_voices, polyphony_limit, voice_stealing_count, до 32 слотов в массиве фиксированного размера) + атомарное `VoiceSnapshotStore`.
      - `SequencerSnapshot` (active_tracks, track_mask, tick, sample_position, total_samples, loop_count, form_loop_count, section_index/pass, playing, pending_switch, pending_section, current_cue, pending_cue, last_marker, последние note-on/note-off метаданные: канал, is_on, frequency и монотонный `last_note_serial`) + `SequencerSnapshotStore`.
      - `SfxEngineSnapshot` (active_instances, max_instances, cooldown_active, rate_limited_events, suppressed_events, dropped_events, volume) + `SfxSnapshotStore` — общий движковый тип, который игра/тест/движок публикует извне через `publish` без зависимости syringa-p от игрового SfxDirector.
      - `EffectsSnapshot::capture(&AudioEffects)` (music/sfx sends, delay/reverb/distortion параметры, 3 флага bypass на шину — чтение только публичными геттерами без мьютексов).
      - `OutputMetricsSnapshot` (underrun_count, stream_errors, render_block_ns, budget_ns, budget_overruns) + `OutputMetricsStore`.
      - Все атомарные хранилища используют seqlock-схему на чистых безопасных атомиках (без `UnsafeCell` и небезопасного кода) с проверкой чётной версии до/после чтения — ни мьютексов, ни аллокаций, ни блокировок.

    - Lock-free кольцо нотных событий: `note_event_ring(capacity)` (`NoteEventProducer` не `Clone`, `NoteEventConsumer`) на атомарных seqlock-защищённых слотах (безопасный Rust без `UnsafeCell`), типы `NoteEventKind`/`SequencerNoteEvent` (`sample_time`, `channel`, `kind`, `frequency`, `velocity`) с `drop-oldest` переполнением и счётчиком `lost_events`. Конвертер `note_events_to_timeline(events, channels, sample_rate) -> TimelineLanes` строит интервалы нот по дорожкам из событий note-on/note-off для таймлайн-представлений.

    Проверки:
    - Unit-тесты: переполнение PCM tap 64 слота на 100 сэмплах выдаёт ровно сэмплы 36..99 по порядку и `lost_samples == 36` (1 событие переполнения), последующая неполная доза потерь не даёт, стерео-блок интерливирован правильно, при выключенном флаге сбор не идёт. Hub проверен по всем 14 источникам. Кольцо событий проверено на точном порядке и полях 4 событий, конверсии в `TimelineLanes` (активные интервалы на дорожках 0 и 1) и переполнении 40 событий в 16 слотов (сохраняются 24..40, потерь ровно 24). Все 5 хранилищ снимков сериализуются и десериализуются JSON и равны исходным `PartialEq`; `EffectsSnapshot` верно читает sends и bypass.
    - Интеграционный GlobalAlloc-тест `tests/audio_telemetry_allocations.rs` (отдельный процесс, 1 тест): 50 000 итераций `push_pcm`+`push_sample`+`push_note_event` при переполнении колец и отсутствии чтения дали **0 аллокаций** на producer-стороне; после цикла consumer получил ровно последние 64 сэмпла (последний = 49 999.0) и последние 32 события (sample_time = 49 999) с точными счётчиками потерь.
    - Полные проверки workspace: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` — всё зелёное (241 unit nomatod, 142 unit syringa-p, все интеграционные, редактор и doctest тесты).
created_at: 2026-12-31T12:16:21.0955658Z
updated_at: 2026-12-31T12:50:54.9521554Z
completed_at: 2026-12-31T12:50:54.9521554Z
reopened_at: null
deleted_at: null
---

В том же подмодуле syringa-p реализовать неблокирующие точки снятия (tap) на базе ringbuf (уже в зависимостях syringa-p) SPSC или предвыделенных lock-free слотов: producer для audio callback без аллокаций и мьютексов (push/try_push по слайсам без выделений, сброс сэмплов никогда не задерживает рендер), consumer на стороне вызывающего потока; переполнение обрабатывается политикой drop-oldest (выталкивание старого потребителем или producer-side вытеснение) и атомарными счётчиками потерянных сэмплов/переполнений. Наборы типов идентификации источников (TapSource: Master, MusicBus, SfxBus, Voices, EffectsSend/Return, Delay/Reverb/Distortion, MixerBus и т.п.). Структурированные снимки состояния без сэмплов (Copy, serde при необходимости): голоса (VoiceKind/роль, активность, приоритет/age, active_voices, polyphony_limit, voice_stealing_count), секвенсор (активные дорожки, последние note-on/note-off события в кольцевом буфере событий, sample_position, tick, loop_count, текущий и pending формат/трек), SFX (общий движковый снимок активных экземпляров/счётчиков cooldown/rate-limit/suppressed/громкости, который движок может публиковать из аудиотракта или заполнять игра/тест без зависимости syringa-p от SfxDirector игры), параметры и bypass эффектов (Delay/Reverb/Distortion params + sends + bypass), метрики AudioOutput (underrun, stream_errors, render_block_duration). Все точки снятия работают и с живым потоком, и с офлайн-блоками/буферами PCM (методы push_pcm/push_stereo_block для офлайна).

<!-- tasking-decompose:fingerprint=0e93f8570d4c2f1c19dc00be520a1e63ed36670e219a865d320c9b474bea893f:index=1 -->
