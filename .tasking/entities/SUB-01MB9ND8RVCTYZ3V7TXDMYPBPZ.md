---
schema: 1
id: SUB-01MB9ND8RVCTYZ3V7TXDMYPBPZ
kind: subtask
title: Добавить постоянные specimen, PNG и метрики читаемости
priority: 30
parent: TSK-01MB8N27N2SY0ST64HP1F5N0RT
result: 'Выполнено коммитом 870d21a. Постоянные tests в neurocast.rs покрывают core/extended ranges, designed-not-fallback, stable CJK/emoji fallback, x/cap metrics и side clearance; исправлены W, f/j/r/u/w/z, ligatures, Greek/Cyrillic advances и composition advance centering. Итоговая native TextRun grayscale 1920x1080 page содержит 18/24/40 px, mixed scripts, fallback и digits 0–9 в колонку: target/visual-diagnostics/fonts/neurocast-specimen.svg и .png. PNG пишет один OffscreenSceneRenderer test под offscreen_test_lock; кадр визуально прочитан, digits/HUD пересечения исправлены разделением строк. audio_graphs_smoke: 24 frames, live/recording 9+9; spectrogram_render_smoke: 16 frames, SVG/geometry валидны. Зелёные fmt, clippy --workspace -D warnings, cargo test --workspace --test-threads=1 (214 engine + остальные пакеты/integration/doc).'
created_at: 2027-01-01T22:20:00.1556729Z
updated_at: 2027-01-01T22:51:18.7460818Z
completed_at: 2027-01-01T22:51:18.7460818Z
reopened_at: null
deleted_at: null
---

Первая часть TSK-01MB8N27N2SY0ST64HP1F5N0RT. Постоянный тест/команда для target/visual-diagnostics/fonts/: SVG всех покрытых ranges, 18/24/40 px 1080p, HUD digits в колонку, mixed scripts, CJK/emoji fallback, grayscale. Один GPU PNG test через OffscreenSceneRenderer и offscreen_test_lock. Автотесты side clearance при letterspacing 0, x/cap metrics, range→codepoints designed-not-fallback, stable fallback. Прогнать audio_graphs_smoke/спектрограммы и workspace checks. Коммит.
