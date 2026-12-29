---
schema: 1
id: SUB-01MB211Y4F8FR5C41CMCRQ6ZWD
kind: subtask
title: Добавить векторную визуализацию и smoke тестовой комнаты
priority: 10
parent: TSK-01MB1KV6C9P48JWCBHPP4131X1
depends_on:
    - SUB-01MB2118AXT843M5BZ3XB28B53
result: Реализована векторная визуализация по DOC-01MB1TTCTZ8JMP3TX20P23GRKE (разделы 3–5, 10, 12), коммит 7cb768a. Ground имеет wedge/три опоры и отдельный сенсор, Flying — ромб и два крыла, Stationary — опорную базу и турель; позы меняются при Telegraph. Геометрические warning/danger telegraphs остаются без debug и цветового flash, радиус/FOV/линии цели отключаются EnemyDebugDraw. Три теста проверяют уникальные силуэты и tessellation, telegraph и debug после смерти. --enemy-smoke запускает реальную wgpu-комнату, ground/flying/stationary, повторное обнаружение, потерю, melee/projectile атаки и смерть; два разных render schedules дают идентичную симуляцию. Smoke прошёл с 9 атаками. Стандартные проверки зелёные, 144 теста.
created_at: 2026-12-29T23:09:36.271163Z
updated_at: 2026-12-29T23:23:05.081652Z
completed_at: 2026-12-29T23:23:05.081652Z
reopened_at: null
deleted_at: null
---

Отобразить прототипы врагов векторными средствами с учётом DOC-01MB1TTCTZ8JMP3TX20P23GRKE, состояния атаки и debug-сенсоры. Добавить --enemy-smoke с реальной комнатой, переходами обнаружение/потеря/атака/смерть и проверкой независимости от кадровой дискретизации.
