---
schema: 1
id: DOC-01MB9ZS7V65DZP86RCPGRM5ZTB
title: Neurocast — реестр текстовых экранов и чек-лист приёмки
entity_id: STO-01MB8NSZMND9GGVWFTS817F1KP
created_at: 2027-01-02T01:21:18.1829449Z
updated_at: 2027-01-02T01:21:18.1829449Z
deleted_at: null
---

# Neurocast: реестр текстовых экранов и чек-лист приёмки

Связано с `TSK-01MB8NVC4E2MJFCXE10NK5E35E` и нормой `DOC-01MB1TTCTZ8JMP3TX20P23GRKE` (раздел 18 и «Фирменный шрифт»). Источники указаны по production draw/layout-коду на момент после полного перехода на Neurocast.

## 1. Как читать размеры

В игре и редакторе основная камера обычно имеет `world_height=12`. Поэтому при 1080p `0.20` font units примерно равны 18 px, `0.27` — 24 px, `0.44` — 40 px. При 720p те же значения дают 12/16/30 px и обязательно проверяются отдельно. В графиках движка размер часто вычисляется от размера панели; там указан диапазон, а не предполагаемая фиксированная величина.

## 2. Игра

| Экран/состояние | Источник текста и draw path | Размеры/роли | Зоны риска и проверки |
|---|---|---|---|
| Главное меню | `menu.rs` → `menu_visual.rs`; заголовок `NOMATOD` — литерал, пункты — localization keys | заголовок 0.75 (~68 px); пункты 0.34 (~31 px); prompts 0.18 (~16 px) | enabled/disabled контраст, длинные переводы пунктов, две колонки keyboard/gamepad подсказок, safe area по Y |
| Пауза | `MenuView::Pause`, тот же `menu_visual.rs` | заголовок 0.60 (~54 px); пункты 0.34; prompts 0.18 | `Return to operator selection` и локализованные длинные пункты; не перекрывать игровой контекст при возврате |
| Настройки и rebind | `settings.rs` → `menu_visual.rs`; labels/значения через localizer + `Debug` имена bindings | заголовок 0.48 (~43 px); labels 0.25 (~23 px); values 0.22 (~20 px); capture/conflict 0.23 | колонка label/value, проценты и цифры, длинные `keyboard / gamepad` bindings, capture и конфликт не должны перекрываться |
| Выбор уровня | `CampaignState::LevelSelect` → `campaign_screens.rs` → `campaign_screens_visual.rs` | заголовок 0.48; строки 0.30 (~27 px); номер/status 0.25 | 30+ элементов и scroll, locked/completed, двузначные номера, широкие названия уровней |
| Выбор оператора | `CampaignState::OperatorSelect` → те же файлы | заголовок 0.46 (~41 px); имя 0.31 (~28 px); role/age 0.20 (~18 px); description 0.19 (~17 px); stats/quote 0.18 | шесть карточек 3×2, role/age колонки, перенос description, stats HP/Run/Jump, quote. После приёмки строки идут вниз по Y; регрессия этого инварианта запрещена |
| Briefing | `CampaignState::Briefing` → `campaign_screens_visual.rs`; `BriefingModel` localization keys | заголовок/основной текст по общим screen styles; малые intel/unknown строки | неполная развединформация, длинные summary/intel, unknown-разрывы, перенос без выхода за panel |
| Equipment активного оператора | `CampaignState::Equipment` и `MenuView::Equipment` → `arsenal.rs`/`arsenal_visual.rs` | заголовок 0.44; фаза/секции 0.25; имена 0.20–0.22; stats 0.18–0.20; малые status 0.13–0.14 | разделение правок в попытке/между уровнями, колонки quality/equipped, длинные artifact/weapon names, символ ◆ |
| Арсенал бригады | тот же `arsenal_visual.rs`, inspected operator + все шесть loadouts | заголовок 0.44; секции 0.25; operator/artifact 0.20–0.29; stats 0.18–0.20 | disabled операторы в попытке, quality/efficiency цифры, правая inspector-колонка, нижняя полоса equipped item |
| HUD здоровья/энергии/оружия | `hud.rs` → `hud_visual.rs`; локализованные labels + real-time numbers | labels 0.16–0.19 (~14–17 px); boss title 0.23; boss HP 0.19 | табличные цифры и `current / maximum`, динамическая ширина, weapon name, HUD не перекрывает telegraphs/эвакуацию |
| HUD boss/artifacts/checkpoint | тот же `hud_visual.rs` | boss 0.23; notices 0.22–0.23; checkpoint ID 0.15 | долгоживущие/одновременные notices, checkpoint ID и boss name, границы экрана |
| HUD tutorial/quotes/prompts | тот же path; `TutorialModel`, localization | prompt/quote 0.24–0.25; tutorial 0.20; navigation 0.18 | правая панель, две строки, wrapped text вниз, не блокировать movement и не перекрывать обязательные telegraphs |
| Поражение (`Dead`) | `results.rs` → `results_visual.rs`; `ResultKind::Death` | title 0.52 (~47 px); detail 0.27; attempt/operator 0.24; artifacts 0.23–0.25 | death cause, отсутствие artifacts, retry/return подсказки, реальный оператор и attempt |
| Эвакуация (`Results`) | тот же path; `ResultKind::Evacuation` | те же роли | список реально собранных artifacts, Continue/Return, длинные имена |
| Финал (`CampaignComplete`) | тот же path; `ResultKind::CampaignComplete` | те же роли | финальная деталь и возврат к уровням, полный список наград без выхода за safe area |
| Audio overlay F3/F4 | `application_audio.rs` → `syringa-p::audio::viz::overlay_panel`; реальные telemetry строки | динамические labels/values девяти панелей; header и axes по размеру панели | overlay может занимать весь экран; переключение Live/Recording, peak/RMS/dBFS, cues/tracks, читаемость и контраст, переполнение чисел |
| Diagnostics/debug overlays | `diagnostics.rs`, `diagnostics_smoke.rs`, `application_audio.rs` | малые debug labels и числовые counters | включение/выключение без изменения симуляции, FPS/metrics ring, отсутствие NaN и обрезки |
| Локализация | `localization.rs`, JSON catalogs, plural formatting | все вышеуказанные роли | missing keys/args diagnostic, произвольные языки, plural one/other, расширение строк без hardcoded английской ширины |

## 3. Standalone music/SFX editor

Общий path: `main.rs`/`lib.rs` → `EditorPanel::ALL` → соответствующие `overview.rs`, `patch_lab.rs`, `score_view.rs`, `mixer_fx.rs`, `sfx_lab.rs`, `capabilities.rs`. Текст идёт через `TextRun`/`draw_text` и `VectorFont::neurocast`.

| Панель/состояние | Источник | Размеры/роли | Риски |
|---|---|---|---|
| Overview / Signal | `overview.rs`, live engine state, engine viz | header 0.38 (~34 px); tabs/labels примерно 0.16–0.22 (~14–20 px); малые hints | instrument/tempo/transport, loop/section jump, Live/Recording, плотные waveform/spectrum/spectrogram/voice labels |
| Overview / Tracks & FX | тот же Overview, `viz` instrument/effects panels | те же | note timeline, mixer values, output load, выравнивание осей и чисел |
| FM Patch / operator scopes | `patch_lab.rs`, `FmPatch` model и preset names | header/labels/numbers по общему editor диапазону | 4 оператора, 4×4 matrix от −8 до +8, ADSR/LFO/pan/sends, library/preset names, global subpage |
| Sequencer / Params и Grid | `score_view.rs`, project/score model | labels/notes/ticks; fitted text по max width | 8 дорожек, ноты и длительности, cursor/tick numbers, section/form строка, hotkeys внизу, scroll/zoom |
| FX & Mixer | `mixer_fx.rs`, `LiveAudioCore` settings | sliders/values | delay/reverb/distortion, feedback 0..0.85, bus volumes, mute/solo/bypass, числа и рус/англ расширение |
| SFX & Voices | `sfx_lab.rs`, `SfxResource` | parameter rows/status | patch links/inline, ADSR, variation/cooldown/priority, voice limit/stealing, audition expiry/status |
| API Checklist | `capabilities.rs`, `ENGINE_CAPABILITY_REGISTRY` | группы, 48 пунктов, API paths и status | длинные Rust identifiers, группа/выбор, apply status, правая detail panel |
| Resource browser | `resource_store.rs` + Overview UI | `[MUS]/[SFX]/[PAT]`, `*`, `!ERR`, file IDs | длинные пути/IDs, сортировка, Open/Save/Revert/Close, независимые drafts |
| Save/Revert и ошибки ресурсов | `ResourceWorkspace`, `status`, `last_resource_errors` | малые status/error строки | несколько ошибок с field paths, длинный JSON path, невалидный ввод не закрывает окно, сообщения не обрезаны |
| Общие editor prompts | `lib.rs`, keyboard/gamepad/mouse handlers | нижние hints 18 px-эквивалент при 1080p | Tab/1–6, Ctrl+S/R, arrows, Space/Enter, геймпад prompts, полная навигация без мыши |

## 4. Движковые диагностические представления

| Представление | Источник | Размеры/риски |
|---|---|---|
| `AudioDiagnosticsPanel` (9 представлений) | `audio/viz.rs`, `viz/instrument_panels.rs`, `viz/effects_load_panels.rs` | labels примерно `panel_height*0.068` или явные 0.07–0.34; риски — axes ticks, dB/Hz/s, cue/track IDs, peak labels и плотные панели |
| `AudioDebugOverlay` Live/Recording | `audio/viz/overlay_panel.rs` | девять панелей на одном экране, telemetry values, header, отсутствие слипания при 18 px |
| Спектрограммы | `audio/spectrogram.rs` | `plot.font_size`, labels 0.86×; риски — log ticks, colorbar, временная шкала, SVG/PNG экспорт |
| Audio reports | `audio/report.rs` | title `h*0.14`, labels `h*0.11`, verdict 0.34; риски — pass/fail, scenario IDs, numeric metrics |
| Overlay/comparison | `audio/comparison.rs` | labels 0.85×, адаптивные 0.07–0.2; риски — expected/actual, difference maps, issue labels, colorbar |
| Renderer smoke | `bin/audio_graphs_smoke.rs`, `bin/spectrogram_render_smoke.rs` | реальные presented frames и текст графиков; проверять не только exit code, но и экспортированные изображения |

## 5. Будущие редакторы

- `nomatod-level-editor`: эпик `EPI-01MB8MKMFMY8RRSQ5TS3RPJJGH`. Будущие текстовые зоны — zone/connection IDs, encounter/trigger/checkpoint IDs, validation errors, playtest HUD, route timings и replay controls. Использует Neurocast и этот чек-лист при появлении UI.
- `syringa-visual-editor`: эпик `EPI-01MB8KNEKFS8YH42Q2YM3MX15X`. Будущие зоны — ресурсные IDs, mesh/rig/clip/material fields, validation errors, preview HUD и navigation. Требования те же, без bitmap atlas.
- `nomatod-entity-editor`: эпик прототипа `EPI-01MB1KHP2WHB7RNRQPH1KJ1DK7`, история `STO-01MB8NBS3GV92GKXPM3NSQBTRY`. Будущие зоны — enemy/weapon/artifact/operator IDs, AI parameters, behavior sandbox timeline, до/после метрики и атомарное сохранение.

## 6. Чек-лист приёмки каждого экрана

1. **Покрытие состояний.** Проверены начальное, focused/selected, disabled, пустое, максимально заполненное и error states; fast A→B→A не меняет layout непредсказуемо.
2. **Обрезка и переполнение.** Нет клиппинга glyph contours, выхода за panel/safe area, наложения колонок или выхода за viewport. Длинные локализованные строки и IDs проверены явно.
3. **Переносы.** Слова не разрываются без необходимости; длинные слова делятся безопасно; combining marks остаются с базой; строки идут вниз по Y и не слипаются при 18 px. Текущий `line_height=font_size*1.35` является baseline для игровых panels.
4. **Иерархия.** При 1080p минимальный основной малый текст — 18 px, основной — 24 px, заголовки — 40–56 px. Исключения для diagnostic axes фиксируются и проверяются на реальном изображении, а не используются для обхода читаемости.
5. **Метрики.** Межбуквенный интервал 0 не приводит к слиянию; `I/l/1`, `O/0`, `rn/m` различимы; цифры HUD 0–9 имеют одинаковый advance и выравнивание колонок/дробей не скачет.
6. **Контраст и grayscale.** Текст/фон имеют WCAG relative-luminance contrast не ниже 4.5:1. Focus, warning, disabled и error различимы также в grayscale и не зависят только от цвета.
7. **Два разрешения.** Сохранены и прочитаны кадры 1280×720 и 1920×1080. Дополнительно проверяется resize без потери safe area.
8. **Ввод.** Все действия доступны клавиатурой и геймпадом; prompts соответствуют активному устройству и hotplug. Мышь остаётся опциональной; focus/scroll не ломаются.
9. **Fallback и Unicode.** Непокрытый CJK/emoji даёт один и тот же designed fallback с корректным advance, без паники/NaN. Combining marks имеют zero advance и прикрепляются к базе.
10. **Доказательства.** Снимки сохраняются только в `target/visual-diagnostics/`; тесты проверяют реальную `Scene`/tessellation, а визуальный PNG читается отдельно. Изменения сравниваются с предыдущим кадром, замечания исправляются до закрытия экрана.
