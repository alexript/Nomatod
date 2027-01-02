---
schema: 1
id: DOC-01MBA2CA3WQMCPEZRM217Z6ZM2
title: Neurocast — отклонения базового визуального аудита
entity_id: STO-01MB8NSZMND9GGVWFTS817F1KP
created_at: 2027-01-02T02:06:40.252344Z
updated_at: 2027-01-02T02:06:40.252344Z
deleted_at: null
---

# Neurocast: отклонения базового визуального аудита

Связанный чек-лист и реестр: `DOC-01MB9ZS7V65DZP86RCPGRM5ZTB`. Набор: `target/visual-diagnostics/font-screens/manifest.json`, 44 PNG. Контактные листы `game-{1280,1920}.png` и `editor-{1280,1920}.png` прочитаны вместе с полноразмерными кадрами критичных экранов.

## Проверенные группы без найденных отклонений композиции

- Main menu, level select, operator select, equipment/brigade arsenal, briefing, playing HUD, pause, settings, death, evacuation и campaign-complete: текст видим, иерархия и safe area сохранены, operator description переносится вниз без наложения role.
- Все шесть основных editor panels, включая Patch global, Sequencer grid, FX, SFX и API Checklist: строки и колонки читаемы, keyboard/gamepad prompts находятся в кадре.
- Resource empty state и selected resource detail: после установки selected row на файл видны ID/kind/dirty/validation. Это была исправленная настройка capture, а не production-правка.
- Цифры HUD и основные текстовые метрики не демонстрируют слипания glyph contours; критичные пары остаются различимыми.

## Найденные отклонения

| Экран/представление | Доказательство | Отклонение | Предполагаемый тип правки |
|---|---|---|---|
| Editor resource browser / error | `editor/1280x720/10_resource_error.png`, `editor/1920x1080/10_resource_error.png` | `Last action error` обрезается справа; длинный path + field path не помещается в одну строку. Нижняя глобальная Error также упирается в предел строки | **Разметка:** wrapping/clipping по доступной ширине, несколько строк с увеличенным detail-height; не сокращать field path молча |
| Editor resource browser / file row | тот же кадр | `file_name` в левой колонке визуально обрывается без читаемого признака продолжения | **Разметка:** отдельные fitted widths для file/id, явный ellipsis или перенос; сохранить полный текст в detail |
| Editor Overview / Tracks & FX | `editor/1280x720/07_overview_tracks_fx.png` и 1920-версия | Заголовки `Bus & returns`, `Delay echoes` упираются в соседние panels; нижние labels `M/S/Dly/Rvb/Dst` пересекаются | **Layout constants + text sizing:** зарезервировать title row, clipped/fitted text по rect, вычислить non-overlapping label positions |
| Game F3 overlay / Effects & mixer | `1280x720/00008-paused.png` и 1920-версия | Та же effects panel имеет clipped `Delay echoes`; несколько малых labels пересекаются в нижней части | **Общий engine viz layout:** исправить один production draw path, который используется игрой и редактором |
| Engine spectrum axes | F3 кадр и `editor/*/01_overview.png` | `10kHz` и `20kHz` сливаются на правом краю log axis | **Tick layout:** collision detection/отбор ticks, отступ от правого края или уменьшение fitted label без изменения данных |
| Плотные numeric panels вообще | F3, Overview Signal/Tracks & FX | Некоторые axis/peak labels приближаются к границе панели и друг к другу; на 720p читаемость хуже | **Размеры + safe inset:** минимальный внутренний inset и проверка 18 px/720p на реальном PNG |

## Следующие действия

Эти пункты передаются в последующие задачи подгонки соответствующих экранов. Закрытие этих задач должно ссылаться на новые кадры с теми же именами и показывать отсутствие clipping/overlap на обоих размерах. Сама baseline-задача фиксирует существующее состояние и не помечает перечисленные дефекты как исправленные.
