---
schema: 1
id: SUB-01MB9BFF0Q4N98DBHZG36EVBYC
kind: subtask
title: Спроектировать Neurocast ASCII, Latin и Greek glyphs
priority: 30
parent: TSK-01MB8N22B5WPD35KKV4DBCXJEF
depends_on:
    - SUB-01MB9BFF0Q4N98DBHZG14A6RA4
created_at: 2027-01-01T19:26:26.3270504Z
updated_at: 2027-01-01T19:26:26.3270504Z
completed_at: null
reopened_at: null
deleted_at: null
---

Вторая часть после схемы. Создать neurocast-core.json и packs по необходимости: полный printable ASCII 95, space/NBSP, Latin-1 и Latin Ext-A через базовые glyphs+marks, ключевые combining marks, базовый Greek 24 uppercase+24 lowercase и необходимые варианты. Реализовать различимость I/l/1, O/0, rn/m, открытые апертуры, optical compensation и одинаковый digit advance. Подключить strict load/validate к существующим engine tests, проверить покрытие этих ranges и все composition links. Не менять Roboto. Добавить CPU-only SVG specimen этих наборов в target/visual-diagnostics/fonts/. fmt/clippy/tests syringa-p, коммит.

<!-- tasking-decompose:fingerprint=ad6de349b582a575a20fc8f5c7047c98e9e62d65962a65c3b4c165d8d2b8201b:index=1 -->
