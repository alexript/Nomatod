---
schema: 1
id: DOC-01MBA2CA3WQMCPEZRM217Z6ZM2
title: Neurocast — отклонения базового визуального аудита
entity_id: STO-01MB8NSZMND9GGVWFTS817F1KP
created_at: 2027-01-02T02:06:40.252344Z
updated_at: 2027-01-02T04:44:08.2469554Z
deleted_at: null
---

# Neurocast: отклонения базового визуального аудита

Связанный чек-лист и реестр: `DOC-01MB9ZS7V65DZP86RCPGRM5ZTB`. Набор: `target/visual-diagnostics/font-screens/manifest.json`, 44 PNG. Контактные листы `game-{1280,1920}.png` и `editor-{1280,1920}.png` прочитаны вместе с полноразмерными кадрами критичных экранов.

## Проверенные группы без найденных отклонений композиции

- Main menu, level select, operator select, equipment/brigade arsenal, briefing, playing HUD, pause, settings, death, evacuation и campaign-complete: текст видим, иерархия и safe area сохранены, operator description переносится вниз без наложения role.
- Все шесть основных editor panels, включая Patch global, Sequencer grid, FX, SFX и API Checklist: строки и колонки читаемы, keyboard/gamepad prompts находятся в кадре.
- Resource empty state и selected resource detail: после установки selected row на файл видны ID/kind/dirty/validation. Это была исправленная настройка capture, а не production-правка.
- Цифры HUD и основные текстовые метрики не демонстрируют слипания glyph contours; критичные пары остаются различимыми.

## Найденные отклонения и текущий статус

| Экран/представление | Доказательство | Отклонение | Тип правки | Статус |
|---|---|---|---|---|
| Editor resource browser / error | `editor/1280x720/10_resource_error.png`, `editor/1920x1080/10_resource_error.png` | `Last action error` обрезался справа; длинный path + field path не помещались в одну строку | **Разметка:** wrapping полного текста по доступной ширине | **Исправлено и проверено на новых PNG в `f1dede3`** |
| Editor resource browser / file row | тот же кадр | `file_name` визуально обрывался без читаемого признака продолжения | **Разметка:** явный `…`, полный path остаётся в detail и wrapped error | **Исправлено и проверено в `f1dede3`** |
| Editor Overview / Tracks & FX | `editor/1280x720/07_overview_tracks_fx.png` и 1920-версия | Заголовки `Bus & returns`, `Delay echoes` упираются в соседние panels; нижние labels `M/S/Dly/Rvb/Dst` пересекаются | **Layout constants + text sizing:** title fit, categorical labels без numeric ticks | **Исправлено в `62ea086`**, требуется обновлённый editor snapshot в его задаче |
| Game F3 overlay / Effects & mixer | `1280x720/00008-paused.png` и 1920-версия | Та же effects panel имеет clipped `Delay echoes`; несколько малых labels пересекаются в нижней части | **Общий engine viz layout:** один production draw path для игры и редактора | **Исправлено и проверено на новых PNG в `62ea086`** |
| Engine spectrum axes | F3 кадр и `editor/*/01_overview.png` | `10kHz` и `20kHz` сливаются на правом краю log axis | **Tick layout:** фактические widths, collision detection, safe inset, приоритет правого tick | **Исправлено и проверено в `62ea086`** |
| Плотные numeric panels вообще | F3, Overview Signal/Tracks & FX | Некоторые axis/peak labels приближаются к границе панели и друг к другу; на 720p читаемость хуже | **Размеры + safe inset:** минимальный внутренний inset и проверка 18 px/720p на реальном PNG | **F3/mini-plot примеры исправлены**; остальные editor panels проверяются в editor задаче |

## Верификация исправлений

`62ea086` добавляет fitted mini-plot titles, фактические text-width insets для numeric ticks, отключение неинформативных numeric ticks у categorical bus bars и centered bar labels. Spectrum labels раскладываются справа налево с collision detection: `20kHz` сохраняется, конфликтующий `10kHz` отбрасывается. Regression test `spectrum_tick_labels_keep_right_edge_and_do_not_overlap` проверяет границы и непересечение. Новые `font-screens/{1280x720,1920x1080}/00008-paused.png` прочитаны; заголовки и labels не пересекаются.

`f1dede3` добавляет `draw_wrapped_text` для Last action/global Error и явный ellipsis в `truncate_to_width`. Полный field path сохраняется, короткие строки остаются неизменными. Тесты покрывают ellipsis, short text и wrapped long path; новые resource error PNG в обоих размерах прочитаны. Resource CLI и headless scenario также прошли.

## Следующие действия

Осталась финальная editor-подзадача: прочитать все шесть панелей после общих engine fixes и подтвердить отсутствие оставшихся clipping/overlap на обоих размерах.
