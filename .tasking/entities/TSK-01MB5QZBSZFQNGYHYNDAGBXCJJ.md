---
schema: 1
id: TSK-01MB5QZBSZFQNGYHYNDAGBXCJJ
kind: task
title: Внедрить ресурсы в исполняемый файл при компиляции и убрать чтение/хардкод в рантайме
priority: 30
parent: STO-01MB5QWN47V5JJRKJHMQFHRY5Y
depends_on:
    - TSK-01MB5QZBF6M23VYY7EVNZWJS0J
result: |-
    Все аудиоресурсы встраиваются в исполняемый файл на этапе компиляции и играется из памяти без чтения партитур/патчей с диска (коммит 14c7dd0).
    - Автоматический манифест сборки: добавлен `crates/nomatod/build.rs`, который сканирует `content/music`, `content/sfx`, `content/patches` на `*.json` (с `cargo:rerun-if-changed`) и генерирует `$OUT_DIR/audio_resource_manifest.rs` с массивами `(имя_файла, include_str!(...))`. Ручные списки файлов в Rust заменены подключением сгенерированного манифеста через `include!` — новые JSON-файлы в этих каталогах встраиваются при пересборке автоматически без правок Rust-кода.
    - Единый встроенный реестр (`crates/nomatod/src/content/audio_resources.rs`): `embedded_patch_catalog()` объединяет встроенные пресеты движка из `syringa-p/assets/patches` и игровые патчи из `content/patches` (проверка уникальности ID и валидация); `embedded_music_resources()` (8) и `embedded_sfx_resources()` (19) парсятся и проходят валидацию схемы при однократной инициализации `OnceLock`. Поиск ресурсов идёт по стабильному строковому ID (`GameSound::resource_id()` -> `sfx.*` поиск по `id`), независимо от сортировки файлов на диске.
    - Потребители и повторная валидация: `MusicDirector` и `MusicDirector::set_cue` используют `campaign_music::score`, читающий `Score` из встроенного реестра; `SfxDirector`/`GameSound::definition()` (используется `application_audio`, меню и UI-звуками) читает `SfxResource` и `effective_patch` из встроенного реестра. `MusicDirector::new` при инициализации вызывает `validate_embedded_audio_resources()` и возвращает новый вариант ошибки `MusicDirectorError::InvalidEmbeddedResources` при сбое (повторная валидация проходит также в unit-тестах). Smoke `campaign_music_smoke` и `audio_sfx_smoke` работают через эти пути и проверены; добавлен офлайн `--embedded-audio-smoke` (включён в `--regression-smoke`, массив 31 -> 32 сценария) и usage-строка обновлена.
    - Доказательство отсутствия диска и физического встраивания: unit-тест проверяет наличие маркеров ресурсов (`music.biome1`, `music.boss_signal`, `sfx.jump`, `patch.electric_piano`) прямо в байтах скомпилированного исполняемого файла и отсутствие `fs::read`/`read_to_string` в production-части модулей `campaign_music.rs`, `music_director.rs`, `audio_sfx.rs`, `application_audio.rs`, `content/audio_resources.rs`. Интеграционный тест `tests/embedded_audio_clean_dir.rs` копирует `CARGO_BIN_EXE_nomatod` в пустую временную папку и запускает из неё `--embedded-audio-smoke` и `--campaign-music-smoke` (успешно, в папке остаётся только бинарник — CI-безопасно, без зависимости от аудиоустройства).
    - Ручной сценарий на Windows с реальным устройством: копия `target/debug/nomatod.exe` (24,609,280 байт) скопирована в пустой временный каталог вне проекта; из этого каталога выполнены и прошли `--embedded-audio-smoke` (8 музыкальных cue и 19 SFX из памяти), `--campaign-music-smoke` (7 точных переходов), `--audio-sfx-smoke` (реальное устройство Динамики Qualcomm Aqstic 48 кГц, все 19 SFX, bounded chunk-invariant output). После запусков в каталоге остался только `nomatod.exe`; временная папка удалена.
    Проверки: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` зелёные (241 unit-тест nomatod, 1 интеграционный clean-dir тест, 127 unit + 2 интеграционных syringa-p, 4 doctest).
created_at: 2026-12-31T09:47:52.5112473Z
updated_at: 2026-12-31T10:56:33.2832023Z
completed_at: 2026-12-31T10:56:18.4327347Z
reopened_at: null
deleted_at: null
---

Подключить все файлы ресурсов музыки, патчей и SFX к сборке через include_str!/include_bytes! (единый встроенный манифест/реестр ресурсов, собранный на этапе компиляции; при необходимости build.rs только для генерации списка include-ов, без чтения аудиофайлов с диска в рантайме). Перевести MusicDirector, AudioSfx, application_audio, меню и smoke-тесты на загрузку из встроенного реестра. Убедиться, что игра работает из чистого каталога без файлов content/ на диске (перенос только .exe/.bin). Обновить затронутые unit-тесты и campaign_music_smoke / audio_sfx_smoke. Критерий: в скомпилированном бинарнике строки/данные ресурсов присутствуют физически (проверено запуском копии бинарника в пустой временной папке — вся музыка и SFX играют); ни один модуль игры не читает партитуры или патчи с диска во время игры; повторная валидация встроенных ресурсов проходит в тестах и при инициализации.
