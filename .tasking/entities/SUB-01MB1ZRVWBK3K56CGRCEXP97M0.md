---
schema: 1
id: SUB-01MB1ZRVWBK3K56CGRCEXP97M0
kind: subtask
title: Реализовать векторные глифы и text layout
priority: 10
parent: TSK-01MB1M15WPVR7JNSYRDCS61ZYS
result: 'Добавлен graphics::text с VectorFont (ttf-parser 0.25.1), GlyphOutline, TextStyle/Align/Line/Layout/Run. TTF outlines преобразуются в normalized VectorPath с Unicode char handling; layout выполняет word wrap и разбиение длинных слов, explicit newline, Left/Center/Right, scaling и line height. TextLayout рисует fills в Scene без texture atlas. Добавлен векторный Roboto и OFL.txt (SIL OFL 1.1) в assets/fonts. Добавлены 5 unit-тестов: normalized A glyph, длинная локализованная строка с max_width, Unicode/newline, alignment, tessellation. Пройдены fmt, Clippy -D warnings и cargo test --workspace (115 passed).'
created_at: 2026-12-29T22:47:10.475912Z
updated_at: 2026-12-29T22:52:39.7862633Z
completed_at: 2026-12-29T22:52:39.7862633Z
reopened_at: null
deleted_at: null
---

Следуя DOC-01MB1TTCTZ8JMP3TX20P23GRKE (раздел 11), добавить TTF glyph outlines через ttf-parser, VectorFont/TextRun, Unicode layout, переносы длинных строк, Left/Center/Right alignment и scaling. Проверять английский и дополнительный Unicode текст без растровых атласов.

<!-- tasking-decompose:fingerprint=58c936ea8600dbe8eeef764acc5f2e9874a128bfd5ea109da713d505f019d298:index=0 -->
