---
schema: 1
id: STO-01MB8N107Z29H9PKQ1MAR24RR4
kind: story
title: 15. Собственный фирменный шрифт вместо Roboto
priority: 30
parent: EPI-01MB1KHP2WHB7RNRQPH1KJ1DK7
result: 'История завершена. Neurocast реализован как собственный JSON/vector backend syringa-p: 577 glyphs + 35 marks, composition/mirror/scale, combining layout, stable Unicode fallback и packs. Все production/diagnostic вызовы переведены, Roboto/OFL/ttf-parser удалены. Коммиты 6c131a3, fd23164, fc96892, b4e4831, 10dff0b, fe8b89f, a38a956, 870d21a, c0d5249. Workspace fmt/clippy/test и audio smoke зелёные; постоянные specimen SVG/PNG, 6 реальных game-state кадров и 8 editor snapshots визуально приняты в target/visual-diagnostics/fonts/. Wrap Y дефект исправлен regression-тестом.'
created_at: 2027-01-01T12:54:03.7752482Z
updated_at: 2027-01-01T23:33:08.2354258Z
completed_at: 2027-01-01T23:32:14.4583657Z
reopened_at: null
deleted_at: null
---

Требование: заменить встроенный шрифт Roboto на собственный уникальный хорошо читаемый шрифт, соответствующий визуальному своду «Нейролитая механика» (DOC-01MB1TTCTZ8JMP3TX20P23GRKE), и полностью удалить Roboto из проекта.

Текущее состояние (инвентаризация, 2027-01-01):
- Roboto встроен как `crates/syringa-p/assets/fonts/Roboto.ttf` (+ лицензия `OFL.txt`), загружается `VectorFont::roboto()` в `crates/syringa-p/src/graphics/text.rs` через `ttf-parser`, контуры преобразуются в `VectorPath` и заполняются lyon (nonzero fill) как `Paint::Fill`.
- 44 точки вызова `VectorFont::roboto()`/упоминаний в трёх крейтах: `nomatod` (application, application_audio, results_visual, 5 smoke-модулей), `syringa-p` (text tests, offscreen, audio/viz + подпанели, coverage, report, comparison, spectrogram, 2 bin-примера), `syringa-audio-editor` (main, lib doc, capabilities, patch_lab, score_view, sfx_lab, acceptance, export, resource_e2e, resource_ui_tests).
- Зависимость `ttf-parser.workspace = true` используется только текстовым модулем движка.
- Требования свода (раздел 18): глифы только из векторных контуров, bitmap-шрифты и glyph-атласы запрещены; минимальный текст 18 px при 1080p, основной 24 px, заголовки 40–56 px; поддержка локализаций; контраст текста не ниже 4.5:1. Фирменный мотив — разомкнутая скоба с парным нейрошвом; палитра и иерархия цветов определены сводом.
- Локализация: сейчас английская, система рассчитана на произвольное число языков.

Ключевое проектное решение по «полному набору Unicode»: ручной дизайн ~150 000 глифов невозможен и не является целью. «Полный Unicode» реализуется архитектурно: адресация любого кодпоинта Unicode в формате шрифта; спроектированное ядро (ASCII, Latin-1, Latin Extended-A через композицию, кириллица, греческий базовый, пунктуация, валюты, математика/стрелки/геометрические фигуры, употребимые в UI); автоматическая композиция диакритики (base + marks, combining marks с нулевым advance и кластеризацией в layout); детерминированный стильный fallback-глиф (фирменная разомкнутая скоба с парным нейрошвом) для непокрытых кодпоинтов без паник; подключаемые ресурс-паки скриптов (CJK и др.) как будущие версионированные JSON-ресурсы без изменения кода.

Шрифт разрабатывается в движке syringa-p (игрово-агностично), глифы — версионированные текстовые ресурсы (`schema_version: 1`, стабильные ID, `include_str!`-внедрение), стиль по разделам 2, 10, 18 свода: литые фаски, открытые апертуры, разомкнутые скобы, табличные цифры для HUD. Рабочее имя — «Neurocast» (финальное имя утверждается в первой задаче). Готово, когда Roboto и ttf-parser удалены из проекта, все тексты игры/редактора/диагностики рендерятся новым шрифтом, приёмочные проверки зелёные.
