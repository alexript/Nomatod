---
schema: 1
id: SUB-01MB9BFF0Q4N98DBHZG36EVBYC
kind: subtask
title: Спроектировать Neurocast ASCII, Latin и Greek glyphs
priority: 30
parent: TSK-01MB8N22B5WPD35KKV4DBCXJEF
depends_on:
    - SUB-01MB9BFF0Q4N98DBHZG14A6RA4
result: 'Выполнено коммитом fd23164. Добавлен встроенный crates/syringa-p/assets/fonts/neurocast-core.json: 400 glyphs + 30 combining marks; точное покрытие printable ASCII 95, Latin-1 U+00A0..00FF (96), Latin Ext-A U+0100..017F (128), базовые Greek 24 uppercase + 24 lowercase и tonos/dialytika variants. 209 glyphs используют composition, ligatures и особые формы остаются собственными vector strokes; нет TTF/bitmap и изменений Roboto. Добавлены NeurocastResource::core/resolve_all. Тесты подтверждают ranges, все links через strict validate, space/NBSP, digit advance 600, различимость I/l/1 и O/0, rn/m, optical overshoot и finite bounds/tessellation. CPU-only SVG: target/visual-diagnostics/fonts/neurocast-core.svg и neurocast-core-pairs.svg; оба визуально проверены через headless Edge PNG, толщина specimen исправлена. Проверки: fmt, clippy -p syringa-p --all-targets -D warnings, полный cargo test -p syringa-p -- --test-threads=1 — 202 unit + все integration/GPU + 4 doc tests зелёные.'
created_at: 2027-01-01T19:26:26.3270504Z
updated_at: 2027-01-01T20:08:45.1554724Z
completed_at: 2027-01-01T20:08:45.1554724Z
reopened_at: null
deleted_at: null
---

Вторая часть после схемы. Создать neurocast-core.json и packs по необходимости: полный printable ASCII 95, space/NBSP, Latin-1 и Latin Ext-A через базовые glyphs+marks, ключевые combining marks, базовый Greek 24 uppercase+24 lowercase и необходимые варианты. Реализовать различимость I/l/1, O/0, rn/m, открытые апертуры, optical compensation и одинаковый digit advance. Подключить strict load/validate к существующим engine tests, проверить покрытие этих ranges и все composition links. Не менять Roboto. Добавить CPU-only SVG specimen этих наборов в target/visual-diagnostics/fonts/. fmt/clippy/tests syringa-p, коммит.

<!-- tasking-decompose:fingerprint=ad6de349b582a575a20fc8f5c7047c98e9e62d65962a65c3b4c165d8d2b8201b:index=1 -->
