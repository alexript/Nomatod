---
schema: 1
id: TSK-01MB5QZBF6M23VYY7EVNZWJS0J
kind: task
title: Вынести музыку и SFX из Rust-кода в ресурсные файлы
priority: 30
parent: STO-01MB5QWN47V5JJRKJHMQFHRY5Y
depends_on:
    - TSK-01MB5QZB4CD4V0VEWDT27060YT
result: |-
    Музыка кампании и SFX перенесены из Rust-кода в валидируемые JSON-ресурсы с сохранением идентичности звучания (коммит e8abcbf).
    - Музыка: 8 файлов `crates/nomatod/content/music/{menu,level1..level5,boss_signal,evacuation_signal}.json` в схеме `MusicResource` (`schema_version: 1`, стабильные `id` `music.menu`, `music.biome1..5`, `music.boss_signal`, `music.evacuation_signal`). Каждый файл содержит точные ноты, длительности, velocity, частоты, темп, ticks_per_beat, loop_ticks=32, patch_id ссылок на встроенные тембры движка (`patch.bass`, `patch.bell`, `patch.lead` — тембры также хранятся JSON в `syringa-p/assets/patches/`), маркеры сигналов босса/эвакуации и поля разделов/переходов/эффектов. В схеме сразу поддерживаются 4–8 дорожек и полифония 4–8 (у файлов выставлен бюджет polyphony=4 для текущих 3 дорожек). Добавлен `MusicResource::to_score()` и `preset_from_resource_id()` в syringa-p, преобразующие однопаттернный пресетный ресурс в самодостаточный `Score` с `ProgramChange`.
    - SFX: 19 файлов `crates/nomatod/content/sfx/*.json` в схеме `SfxResource` с полными inline FM-патчами (операторы, feedback, ADSR огибающие one-shot, алгоритм, master_level), frequency, velocity, volume=1.0, duration_ticks, cooldown_ticks, tick_rate_hz=60, priority, category, pitch_variation_semitones, velocity_variation. Все 19 проходят `SfxResource::validate` и `effective_patch()`.
    - Загрузка из памяти и очистка .rs: `crates/nomatod/src/content/audio_resources.rs` встраивает все 8 музыкальных и 19 SFX файлов через `include_str!` и парсит/валидирует их один раз через `OnceLock` (`embedded_music_resources()`, `embedded_sfx_resources()`, `music_resource_by_id()`). `campaign_music.rs` теперь содержит только соответствие `MusicCue` ID ресурса и кэш `Score` (`score()`, `level_scores()`), таблицы нот/патчей/фраз удалены. `audio_sfx.rs` получает `GameSound::definition()` и `effective_patch` из `embedded_sfx_resources()` (`GameSound::resource()`/`resource_id()`), все захардкоженные match-таблицы тембров/огибающих/частот и `one_shot` удалены. Проверка grep подтверждает отсутствие `Note {` и `FmPatch::` вне smoke-файлов в `crates/nomatod/src`.
    - Сохранение идентичности: значения `SoundDefinition` и `Score` совпадают с исходными; `content_audit` подтвердил неизменные метрики FM-микса всех 8 композиций (те же peak/RMS/DC, напр. music.biome1 peak=0.080, RMS=0.021). `resource_file_count` в тесте аудита обновлён 17 → 44. Обновлён AGENTS.md.
    Проверки: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (240 nomatod, 127 unit + 2 интеграционных syringa-p, 4 doctest — все зелёные). Smoke: `--campaign-music-smoke`, `--audio-sfx-smoke` (включая реальное устройство 48 кГц, 19 звуков), `--content-audit-smoke` пройдены.
created_at: 2026-12-31T09:47:52.1664925Z
updated_at: 2026-12-31T10:46:27.5304206Z
completed_at: 2026-12-31T10:46:27.5304206Z
reopened_at: null
deleted_at: null
---

Перенести захардкоженные партитуры из crates/nomatod/src/campaign_music.rs, FM-патчи/тембры и инструкции звуков из audio_sfx.rs и других модулей в отдельные файлы ресурсов (music/*.json, sfx/*.json, patches/*.json или согласованная структура). Поддержать 4–8 голосов в схеме ресурса сразу. Сохранить характер и идентичность каждого звука/трека при миграции (или улучшить, если требуется по другим задачам). Критерий: все используемые в игре музыкальные композиции, сигналы босса/эвакуации и SFX полностью представлены файлами ресурсов; файлы проходят валидацию схемы; в исходниках .rs не остаётся таблиц нот/партитур и захардкоженных описаний тембров SFX.
