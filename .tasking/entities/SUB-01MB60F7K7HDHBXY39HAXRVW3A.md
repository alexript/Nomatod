---
schema: 1
id: SUB-01MB60F7K7HDHBXY39HAXRVW3A
kind: subtask
title: Реализовать lock-free tap-каналы, политику потерь и снимки состояния инструментов
priority: 40
parent: TSK-01MB5R8HCZ5AS80MZF1XR534G4
depends_on:
    - SUB-01MB60F7K7HDHBXY39H9P0AS9E
created_at: 2026-12-31T12:16:21.0955658Z
updated_at: 2026-12-31T12:16:21.0955658Z
completed_at: null
reopened_at: null
deleted_at: null
---

В том же подмодуле syringa-p реализовать неблокирующие точки снятия (tap) на базе ringbuf (уже в зависимостях syringa-p) SPSC или предвыделенных lock-free слотов: producer для audio callback без аллокаций и мьютексов (push/try_push по слайсам без выделений, сброс сэмплов никогда не задерживает рендер), consumer на стороне вызывающего потока; переполнение обрабатывается политикой drop-oldest (выталкивание старого потребителем или producer-side вытеснение) и атомарными счётчиками потерянных сэмплов/переполнений. Наборы типов идентификации источников (TapSource: Master, MusicBus, SfxBus, Voices, EffectsSend/Return, Delay/Reverb/Distortion, MixerBus и т.п.). Структурированные снимки состояния без сэмплов (Copy, serde при необходимости): голоса (VoiceKind/роль, активность, приоритет/age, active_voices, polyphony_limit, voice_stealing_count), секвенсор (активные дорожки, последние note-on/note-off события в кольцевом буфере событий, sample_position, tick, loop_count, текущий и pending формат/трек), SFX (общий движковый снимок активных экземпляров/счётчиков cooldown/rate-limit/suppressed/громкости, который движок может публиковать из аудиотракта или заполнять игра/тест без зависимости syringa-p от SfxDirector игры), параметры и bypass эффектов (Delay/Reverb/Distortion params + sends + bypass), метрики AudioOutput (underrun, stream_errors, render_block_duration). Все точки снятия работают и с живым потоком, и с офлайн-блоками/буферами PCM (методы push_pcm/push_stereo_block для офлайна).

<!-- tasking-decompose:fingerprint=0e93f8570d4c2f1c19dc00be520a1e63ed36670e219a865d320c9b474bea893f:index=1 -->
