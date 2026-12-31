---
schema: 1
id: TSK-01MB5QZB4CD4V0VEWDT27060YT
kind: task
title: Спроектировать формат ресурсов музыки, FM-патчей и SFX с валидацией
priority: 30
parent: STO-01MB5QWN47V5JJRKJHMQFHRY5Y
depends_on:
    - TSK-01MB5QXYK89ZSH28VK0K1CJQBB
    - TSK-01MB5QZC6ZBYD2CXS30DZVX4YH
    - TSK-01MB5QZD6F39E2YQS9WTZEY4PA
result: |-
    Спроектирован и реализован JSON-формат аудиоресурсов с валидацией в syringa-p (коммит 8856f6f).
    - Формат: новый публичный модуль `syringa_p::audio::resources` (serde JSON, serde_json перенесён в dependencies syringa-p). Все типы имеют `schema_version` (константа `AUDIO_RESOURCE_SCHEMA_VERSION = 1`), стабильные строковые `id` (проверка правил lowercase ASCII `a-z0-9._-`, длина 1..=128) и `#[serde(deny_unknown_fields)]`.
      - `PatchResource` (`patches/*.json`): полный сериализуемый `FmPatch` (4 оператора ratio/detune/level/feedback/noise_level/ADSR, algorithm, modulation, carriers, master_level, pan, sends, LFO, pitch_envelope + новый сериализуемый параметр `velocity_sensitivity` (экспонента 0..=8, по умолчанию 2.0) и валидация `FmPatch::validate`).
      - `MusicResource` (`music/*.json`): tempo_bpm, ticks_per_beat, polyphony (4..=8, по умолчанию 8), до 8 дорожек в паттерне (`MAX_RESOURCE_TRACKS = 8`) с patch_id и нотами Note (start/duration ticks, frequency, velocity), patterns с loop_ticks и маркерами, sections с повторами и variation_pattern_id, loop_form, `transitions` (boundary loop/section/immediate, crossfade_seconds 0..=5, preserve_timing) и `effects` (sends, delay/reverb/distortion параметры и флаги bypass с проверкой диапазонов, включая feedback <= 0.85). Inline `patches` дополняют внешний каталог. `compile()` возвращает `CompiledMusic` (SongForm + patch_slots + polyphony_limit + effects/transitions) с методом `into_sequencer(sample_rate)` и `effects.apply/apply_to_output`.
      - `SfxResource` (`sfx/*.json`): `patch_id` или inline `patch` (ровно один из двух), envelope override ADSR, frequency, volume, velocity, duration_ticks, cooldown_ticks, tick_rate_hz, priority, category (snake_case enum), pitch_variation_semitones, velocity_variation. `effective_patch()` возвращает готовый FmPatch с учётом огибающей и громкости.
    - Поддержка произвольных патчей в секвенсоре: добавлена компактная инструкция `ProgramSlot { channel, slot }` и таблица до 64 слотов `patch_slots` в `Sequencer` (`from_form_with_patches`, `set_patch_slots`); при отсутствии патча в слоте конструктор/switch возвращает `SequencerError::MissingPatchSlot`.
    - Размещение и чтение из памяти: общие пресеты движка — 14 файлов `crates/syringa-p/assets/patches/*.json`, встраиваемые через `include_str!` и парсящиеся один раз в `builtin_patch_resources()` (OnceLock, без диска в рантайме); пример `examples/export_builtin_patches.rs` регенерирует их. Игровое размещение зафиксировано константами `crates/nomatod/src/content/audio_resources.rs` (`content/{patches,music,sfx}`) и в `AGENTS.md`; функция `parse_embedded_json` парсит текст из `include_str!`/`include_bytes!` из памяти. Пустые подкаталоги в content/ намеренно не созданы (аудит контента допускает только JSON и считает их количество).
    - Валидация отклоняет с понятными путями/сообщениями: битые patch_id и pattern_id, неизвестные поля JSON, неизвестные ID/категории/границы enum, выход за диапазоны (feedback, drive, LFO, ADSR, volume, velocity, crossfade и т.д.), нулевой/отрицательный темп, schema_version != 1, пустые списки tracks и пустые notes в дорожке, >8 дорожек, дубли каналов/ID.
    Проверки: unit-тесты всех схем и отказов, воспроизведение 8-дорожечного ресурса через `into_sequencer` в конечный нешумящий сигнал, совпадение встроенного JSON-каталога с пресетами. Пройдены `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (239 nomatod, 127 unit + 2 интеграционных syringa-p, 4 doctest). Smoke `--content-audit-smoke` пройден.
created_at: 2026-12-31T09:47:51.8205704Z
updated_at: 2026-12-31T10:39:09.797428Z
completed_at: 2026-12-31T10:39:09.797428Z
reopened_at: null
deleted_at: null
---

Недостаток 7. Определить текстовый формат ресурсных файлов (JSON или TOML, согласованный с serde и существующим content/*.json в Nomatod) для: FM-патчей/тембров (операторы, частоты/коэффициенты, огибающие, алгоритм модуляции, feedback, параметры LFO/панорамы), музыкальных партитур (4–8 дорожек, темп, ноты/события, длительности, velocity, циклы/разделы, переходы, настройки и посылы эффектов delay/reverb/distortion) и SFX (инструкции генератора, огибающие, длительность, приоритет, категория, громкость). Формат должен включать версию схемы и стабильные строковые ID ресурсов. Определить размещение файлов (например, crates/nomatod/content/music/ и content/sfx/ либо общие ресурсы syringa-p) и правила чтения только из памяти (ресурсы встраиваются на этапе компиляции через include_str!/include_bytes!, как content/locales/en.json). Предусмотреть общую библиотечную десериализацию/валидацию в syringa-p или отдельном модуле, чтобы ею мог пользоваться и редактор (не привязывая syringa-p к правилам Nomatod). Критерий: схема и типы десериализации поддерживают все параметры движка, включая 8 дорожек и эффекты; валидатор отклоняет битые ссылки на патчи, неизвестные поля/ID, выход за диапазоны параметров, нулевые темпы и пустые треки с понятными сообщениями об ошибках.
