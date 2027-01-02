---
schema: 1
id: TSK-01MB8NVC4E2MJFCXE10NK5E35E
kind: task
title: Составить реестр текстовых экранов и чек-лист проверки
priority: 31
parent: STO-01MB8NSZMND9GGVWFTS817F1KP
depends_on:
    - TSK-01MB8N27N2SY0ST64HP1F5N0RT
result: Создан DOC-01MB9ZS7V65DZP86RCPGRM5ZTB на истории STO-01MB8NSZMND9GGVWFTS817F1KP (tasking commit 0b33d0f). Реестр покрывает все состояния игры, 6 панелей + resource browser/errors редактора, 9 engine viz/overlay, spectrogram/report/comparison и renderer smoke. Для каждого указаны production source path, localization/literals, фактические sizes/roles и риски. Добавлены будущие level/visual/entity editors с эпиками EPI-01MB8MKMFMY8RRSQ5TS3RPJJGH, EPI-01MB8KNEKFS8YH42Q2YM3MX15X, EPI-01MB1KHP2WHB7RNRQPH1KJ1DK7. Чек-лист включает 18/24/40–56 px, wrap вниз, цифры, contrast 4.5:1 grayscale, 720p/1080p, keyboard/gamepad, Unicode/fallback и визуальные доказательства. Изменений вне tasking нет.
created_at: 2027-01-01T13:08:27.9187266Z
updated_at: 2027-01-02T01:21:43.2642597Z
completed_at: 2027-01-02T01:21:43.2642597Z
reopened_at: null
deleted_at: null
---

Первая задача истории 01 эпика приёмки текстовых экранов под фирменный шрифт. Выполняется после приёмки шрифта TSK-01MB8N27N2SY0ST64HP1F5N0RT (история STO-01MB8N107Z29H9PKQ1MAR24RR4): новый шрифт уже внедрён во все вызовы, Roboto и ttf-parser удалены.

Требования:
1. Составить полный реестр экранов/состояний с текстом:
   - игра crates/nomatod/src: главное меню (menu.rs, menu_visual.rs), пауза и настройки (settings.rs), выбор уровня/оператора/briefing (campaign_screens.rs, campaign_screens_visual.rs), арсенал и экипировка бригады (arsenal.rs, arsenal_visual.rs), HUD и подсказки (hud.rs, hud_visual.rs), результаты/эвакуация/поражение (results.rs, results_visual.rs), отладочные оверлеи (diagnostics, audio debug overlay F3/F4), строки локализации (localization.rs);
   - редактор музыки crates/syringa-audio-editor/src: шесть панелей EditorPanel::ALL (Overview, FM Patch, Sequencer, FX & Mixer, SFX & Voices, API Checklist), resource browser, строки Save/Revert, статусы и last_resource_errors;
   - движок crates/syringa-p: панели audio viz (AudioDiagnosticsPanel/AudioDebugOverlay) и текстовые подписи графиков/спектрограмм.
2. Для каждого экрана указать: источники текста (локализация/литералы), используемые размеры и роли (18/24/40 px), зоны риска для новых метрик шрифта (плотные таблицы и колонки, длинные локализованные строки, выравнивание цифр, места, где геометрия разметки завязана на прежние ширины Roboto).
3. Составить чек-лист приёмки одного экрана: отсутствие обрезки/переполнения, корректные переносы, отсутствие слипания строк при 18 px, вертикальный ритм и выравнивание, иерархия заголовков 40–56 px, табличные цифры в HUD, контраст не ниже 4.5:1 (grayscale), safe area, читаемость на 1280x720 и 1920x1080, полная навигация с клавиатуры и геймпада, не обрезанные подсказки клавиш. Чек-лист не противоречит разделу 18 свода DOC-01MB1TTCTZ8JMP3TX20P23GRKE.
4. Реестр и чек-лист сохранить как tasking-документ, привязанный к истории 01; отдельным разделом реестра зафиксировать экраны будущих редакторов (уровней, визуальных ресурсов, сущностей) со ссылкой на их эпики как будущих потребителей шрифта.

Критерии готовности:
- Реестр покрывает 100% экранов с текстом из п.1, для каждого указан источник текста, роли размеров и зоны риска.
- Чек-лист согласован с разделом 18 свода; изменения сущностей/документов — только инструментами tasking.
