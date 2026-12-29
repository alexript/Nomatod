---
schema: 1
id: TSK-01MB1KNDYFW078P1XHPQDS309P
kind: task
title: Реализовать векторный 2D-рендерер на wgpu
priority: 10
parent: STO-01MB1KJVHX514AE1C6VT8PM9YC
depends_on:
    - TSK-01MB1KND1RTGVVSSCSF0ZQD06X
    - TSK-01MB1KNDRSX95B20P80JYCY9NR
result: 'Векторный 2D-рендерер реализован тремя подзадачами по DOC-01MB1TTCTZ8JMP3TX20P23GRKE. Коммиты: 7e3cd5e (Scene API, paths/curves/transforms/camera и lyon tessellation), 1739c93 (WGSL pipeline, buffers, alpha blending, camera uniform, 4x MSAA), 3549d78 (Game::render Frame/Scene и vector smoke). Растровые игровые ресурсы отсутствуют. Реальная сцена содержит fills/strokes/lines/cubic curves и прошла 6 presents на 1280x720 и 900x600. Все 48 unit-тестов, стандартные проверки и остальные smoke-сценарии прошли.'
created_at: 2026-12-29T19:15:34.991293Z
updated_at: 2026-12-29T21:38:36.2970905Z
completed_at: 2026-12-29T21:38:20.0060198Z
reopened_at: null
deleted_at: null
---

Добавить отрисовку линий, кривых, заливок и контуров через CPU/GPU-тесселяцию без растровых картинок, координатные преобразования, сглаживание и корректную работу при разных разрешениях. Критерий: тестовая векторная сцена одинаково читается на поддерживаемых ОС и масштабируется без пиксельной графики.
