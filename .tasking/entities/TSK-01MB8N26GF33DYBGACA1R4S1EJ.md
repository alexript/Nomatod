---
schema: 1
id: TSK-01MB8N26GF33DYBGACA1R4S1EJ
kind: task
title: Перевести все вызовы на новый шрифт и удалить Roboto
priority: 30
parent: STO-01MB8N107Z29H9PKQ1MAR24RR4
depends_on:
    - TSK-01MB8N24VFEC4Z6PER87E875XC
result: 'Выполнено коммитом a38a956 (39 файлов). Все вызовы в игре, движке, диагностике и редакторе переведены на VectorFont::neurocast(), включая overview_cpu_profile. Удалены Roboto.ttf, OFL.txt, roboto()/from_bytes(), TTF branch/OutlineBuilder и ttf-parser из обоих манифестов/Cargo.lock; VectorFont lifetime сохранён без публичного ломающего изменения. Grep по crates/AGENTS/манифестам и Cargo.lock не находит Roboto/ttf-parser/from_bytes; cargo tree -p syringa-p --depth 1 подтверждает удаление. Исторические записи .tasking не изменялись. Зелёные fmt, clippy --workspace --all-targets -D warnings, test --workspace --test-threads=1. Реальные сценарии: cargo run -p nomatod -- --screenshot-smoke (PNG target/visual-diagnostics/fonts/game/00001-smoke.png), --regression-smoke — 33/33; cargo run -p syringa-audio-editor -- --ui-snapshot target/visual-diagnostics/fonts/editor-ui — 8 PNG. Game/Overview/Sequencer/API PNG визуально прочитаны, текст Neurocast читаем. Рабочее дерево чистое.'
created_at: 2027-01-01T12:54:42.9596666Z
updated_at: 2027-01-01T22:19:36.7273048Z
completed_at: 2027-01-01T22:19:36.7273048Z
reopened_at: null
deleted_at: null
---

Четвёртая задача истории STO-01MB8N107Z29H9PKQ1MAR24RR4. Полный переход проекта на фирменный шрифт и физическое удаление Roboto.

Требования:
1. Заменить все 44 точки `VectorFont::roboto()` на новый конструктор: nomatod — `application.rs`, `application_audio.rs`, `results_visual.rs`, `hud_smoke.rs`, `menu_smoke.rs`, `arsenal_smoke.rs`, `campaign_screens_smoke.rs`, `ui_smoke.rs`, `audio_performance_smoke.rs`, `audio_stutter_smoke.rs`; syringa-p — тесты `text.rs`, `offscreen.rs`, `audio/viz.rs`, `audio/viz/instrument_panels.rs`, `audio/viz/overlay_panel.rs`, `audio/viz/effects_load_panels.rs`, `audio/coverage.rs`, `audio/report.rs`, `audio/comparison.rs`, `audio/spectrogram.rs`, `bin/audio_graphs_smoke.rs`, `bin/spectrogram_render_smoke.rs`; syringa-audio-editor — `main.rs`, `lib.rs` (doc), `capabilities.rs`, `patch_lab.rs`, `score_view.rs`, `sfx_lab.rs`, `acceptance.rs`, `export.rs`, `resource_e2e.rs`, `resource_ui_tests.rs`. Также обновить текстовые упоминания Roboto в doc-комментариях и сообщениях (`"Roboto font embedded"` в coverage.rs и т.п.).
2. Удалить файлы `crates/syringa-p/assets/fonts/Roboto.ttf` и `OFL.txt`; удалить метод `VectorFont::robuto()`/`roboto()`, ветку TTF и `from_bytes`, если больше никем не используются; убрать зависимость `ttf-parser` из `crates/syringa-p/Cargo.toml` и workspace-таблицы корневого `Cargo.toml`; проверить `cargo tree`/grep на отсутствие упоминаний.
3. Проверить, что лицензионные атрибуции сторонних шрифтов больше не требуются (MIT-проект без сторонних шрифтовых файлов).
4. Обновить AGENTS.md: упоминание `VectorFont` дополнить фирменным шрифтом (имя, где лежат ресурсы, политика Unicode и fallback), убрать/заменить любые remарки о Roboto; doc-комментарий `syringa-audio-editor/src/lib.rs`.

Критерии готовности:
- `grep -i roboto` по репозиторию даёт 0 совпадений; `ttf-parser` отсутствует в `Cargo.lock` после пересборки.
- Полный прогон: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` — зелёные.
- Реальный пользовательский сценарий: `cargo run -p nomatod` (меню/HUD/уровень) и `cargo run -p syringa-audio-editor -- --ui-snapshot target/visual-diagnostics/fonts/editor-ui` — текст читаем новым шрифтом, снимки сохранены вне git.
- git status не содержит временных файлов; коммит только затронутых файлов (учесть незавершённую работу по скриншотеру в рабочем дереве — не включать её файлы).
