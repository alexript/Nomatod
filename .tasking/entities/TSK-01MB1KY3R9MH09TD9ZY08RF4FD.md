---
schema: 1
id: TSK-01MB1KY3R9MH09TD9ZY08RF4FD
kind: task
title: Реализовать формат и загрузчик уровней
priority: 10
parent: STO-01MB1KJWGS2V4FN6RDT4847M2T
depends_on:
    - TSK-01MB1KNCHK3SCWG50R1XNNSJGF
    - TSK-01MB1KNDCRXWATRZKKPTBXG7TK
    - TSK-01MB1KNE5GD1YX1A7N1JC5MAPZ
    - TSK-01MB1KRAXZ7BHBENKNJV55YYV0
    - TSK-01MB1KRBGZYSJ6YH3QHY2GKTJV
result: 'Формат и загрузчик уровней завершены. Коммит 6af5090: player_spawn, vector visual layers, bounds/ref validation и универсальный CompiledLevel (PlatformWorld + WorldInteractions + encounter plan) с legacy JSON defaults и диагностикой geometry. Коммит 70aba82: --level-loader-smoke с валидной data-only кампанией 30 уровней, ResourceRegistry, реальным прохождением level.map30 до эвакуации, проверками broken refs/out-of-bounds и старого JSON. Новые карты 6–30+ подключаются без изменения игрового цикла. Все стандартные проверки и 177 тестов прошли.'
created_at: 2026-12-29T19:20:19.4653944Z
updated_at: 2026-12-30T00:21:38.1045167Z
completed_at: 2026-12-30T00:21:28.0237131Z
reopened_at: null
deleted_at: null
---

Добавить декларативное описание геометрии, векторных слоёв, spawn points, encounters, чекпоинтов, артефактов, боссов и эвакуации. Валидировать ссылки, границы, обязательные вход/выход и поддерживать независимое добавление уровней 6–30+. Критерий: новая карта подключается данными без изменения игрового цикла, ошибки формата выявляются автоматически.
