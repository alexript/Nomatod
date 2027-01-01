---
schema: 1
id: SUB-01MB9ND8RVCTYZ3V7TXDMYPBPZ
kind: subtask
title: Добавить постоянные specimen, PNG и метрики читаемости
priority: 30
parent: TSK-01MB8N27N2SY0ST64HP1F5N0RT
created_at: 2027-01-01T22:20:00.1556729Z
updated_at: 2027-01-01T22:20:00.1556729Z
completed_at: null
reopened_at: null
deleted_at: null
---

Первая часть TSK-01MB8N27N2SY0ST64HP1F5N0RT. Постоянный тест/команда для target/visual-diagnostics/fonts/: SVG всех покрытых ranges, 18/24/40 px 1080p, HUD digits в колонку, mixed scripts, CJK/emoji fallback, grayscale. Один GPU PNG test через OffscreenSceneRenderer и offscreen_test_lock. Автотесты side clearance при letterspacing 0, x/cap metrics, range→codepoints designed-not-fallback, stable fallback. Прогнать audio_graphs_smoke/спектрограммы и workspace checks. Коммит.
