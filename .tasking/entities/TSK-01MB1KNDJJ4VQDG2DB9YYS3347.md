---
schema: 1
id: TSK-01MB1KNDJJ4VQDG2DB9YYS3347
kind: task
title: Добавить диагностику и отладочные инструменты syringa-p
priority: 20
parent: STO-01MB1KJVAZ0WN1Y7VE2JDYVYDS
depends_on:
    - TSK-01MB1KND1RTGVVSSCSF0ZQD06X
    - TSK-01MB1KND7H441HQN6FCDP0BSR9
result: 'Добавлен syringa_p::diagnostics с DiagnosticsConfig (debug default, release-disabled default), launch flags --diagnostics/--no-diagnostics/--metrics/--debug-collisions/--debug-ai, StructuredLogger с bounded records и target/fields, FrameMetrics с fixed ring и FPS/frame/update/render/dropped lag, DebugOverlay для vector AABB и AI paths. Добавлены 4 unit-теста: optional structured errors, fixed ring FPS, vector overlays, args. --diagnostics-smoke с включёнными overlays вывел source=timeout и 60 FPS/16.67ms; --no-diagnostics отключил diagnostics. Пройдены fmt, Clippy -D warnings и cargo test --workspace (106 passed).'
created_at: 2026-12-29T19:15:34.6101341Z
updated_at: 2026-12-29T22:40:19.142173Z
completed_at: 2026-12-29T22:40:19.142173Z
reopened_at: null
deleted_at: null
---

Реализовать структурированный лог, обработку ошибок, счётчики frame time/FPS, отладочную визуализацию коллизий и AI, управляемые параметры запуска. Критерий: диагностику можно отключить в release, а разработчик видит причину сбоя и основные затраты кадра.
