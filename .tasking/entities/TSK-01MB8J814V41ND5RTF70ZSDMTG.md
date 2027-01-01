---
schema: 1
id: TSK-01MB8J814V41ND5RTF70ZSDMTG
kind: task
title: Написать документацию пользователя редактора музыки
priority: 30
parent: STO-01MB8J7GNVYRV5GYCKJGBS28EQ
depends_on:
    - TSK-01MB8J7TRMSSW9VJJZHRS53P9G
result: 'Коммит 20386d7 Document the music editor user workflow. Добавлен английский `crates/syringa-audio-editor/docs/user-guide.md`: quick start, все 6 панелей, track/pattern/section/loop editing, FM operators/matrix/library, SFX, FX/mixer, Live/Recording/export, resource browser и undo/redo; полный CLI reference со всеми текущими флагами (--project, window/pointer/overview-audio/scenario/ui-snapshot/resource/resource-e2e, music/sfx-id, version/help), keyboard/gamepad/mouse tables, resource schemas и troubleshooting. README содержит quick start, ссылку на гайд и новые native diagnostic commands. AGENTS.md ссылается на оба документа. Инструкции mouse/панелей соответствуют ранее пройденному native pointer-smoke (37/37 на реальном окне), CLI сверен с фактическим `cargo run -p syringa-audio-editor -- --help`. Изменения только docs/README/AGENTS. Пройдены fmt/diff check, clippy --workspace --all-targets -D warnings и cargo test --workspace -- --test-threads=1 (252 Nomatod + 6 bin, 80 editor, 196 engine, integration/doc tests). git status чистый.'
created_at: 2027-01-01T12:05:28.3478546Z
updated_at: 2027-01-01T19:15:55.5640993Z
completed_at: 2027-01-01T19:15:55.5640993Z
reopened_at: null
deleted_at: null
---

Создать документацию пользователя для standalone-редактора музыки и звука `syringa-audio-editor` — целевые читатели: пользователи редактора и агент разработки, который должен уметь пользоваться редактором без чтения исходников.

Формат и расположение: англоязычный Markdown-гайд в репозитории (например `crates/syringa-audio-editor/docs/user-guide.md` плюс краткий `README.md` крейта с quick start); язык — английский (прототип использует английский); без генерации HTML/веб-сайта.

Содержание:
1. Обзор: назначение редактора, связь с движком syringa-p и игровыми ресурсами (`--project <content_dir>`), что редактируется (MusicResource, PatchResource, SfxResource).
2. Запуск: `cargo run -p syringa-audio-editor`, все пользовательские CLI-флаги (`--project`, `--window-smoke`, `--ui-snapshot`, `--resource-smoke`, `--scenario-smoke` и др.) с описанием назначения и примерами.
3. Пошаговые walkthrough'и основных рабочих процессов: создание и редактирование трека (дорожки, паттерны, разделы, вариации, переходы, цикл фрагмента), создание/правка FM-патча (операторы, матрица модуляции, огибающие, пресеты), создание SFX (источник патча, ADSR, категории, вариации), FX & Mixer (шины, sends, лимиты), просмотр сигнала (Overview, Live/Recording, экспорт WAV и графиков), работа с файлами ресурсов (браузер, Ctrl+S/Ctrl+R, ошибки валидации), undo/redo.
4. Полный справочник управления: все клавиши по панелям (Tab/1–6, транспорт P/H/C/F4, X, Space/Enter, M, G/R/Q/E/F/U, Ctrl+Z/Y, O, Ctrl+S/Ctrl+R, Escape) и геймпад-контролы; раздел об управлении мышью — в объёме, фактически реализованном в задаче о поддержке мыши (этим и мотивирована зависимость).
5. Форматы ресурсов: структура JSON-файлов, `schema_version: 1`, стабильные `id`, где лежат встроенные пресеты движка и игровые ресурсы, что валидируется и типичные ошибки.
6. Troubleshooting: частые проблемы (файлы с ошибками, отсутствие GPU для PNG-экспорта, аудиоустройство, отсутствие --project).

Критерии готовности:
- Документ описывает 100% панелей и все пользовательские команды/флаги редактора; каждая инструкция сверена с фактически работающим приложением (прогон по гайду в реальном окне).
- Справочник управления соответствует реализации (включая мышь); AGENTS.md содержит ссылку на гайд.
- Изменения только в документации/README/AGENTS.md; fmt/clippy/test workspace зелёные; коммит, хеш в result.
