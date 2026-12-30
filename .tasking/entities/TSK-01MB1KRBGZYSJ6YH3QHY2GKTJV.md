---
schema: 1
id: TSK-01MB1KRBGZYSJ6YH3QHY2GKTJV
kind: task
title: Реализовать интерактивные объекты игрового мира
priority: 20
parent: STO-01MB1KJVRZKP83EVAAPV3JXMXZ
depends_on:
    - TSK-01MB1KNDCRXWATRZKKPTBXG7TK
    - TSK-01MB1KRAXZ7BHBENKNJV55YYV0
result: 'Интерактивные объекты завершены двумя подзадачами. Коммит 77876dc: обратимо совместимый Level.interactives, валидация ссылок/ID/targets, fixed-tick WorldInteractions для triggers/pickups/doors/checkpoints/boss zones/extraction, события для логики/UI/аудио, реальные enable/disable door solids, persistent pickups/checkpoint и respawn/full reset. Коммит 37e79d8: векторные маркеры по визуальному своду, Action::Interact для клавиатуры/геймпада и --interaction-smoke. Реальный сценарий подтвердил ввод, открытие двери, подбор, checkpoint respawn, boss/extraction events, повтор после смерти и полный retry; специального кода карты нет. Все стандартные проверки, 170 тестов и input smoke прошли.'
created_at: 2026-12-29T19:17:10.8150705Z
updated_at: 2026-12-30T00:03:37.0509847Z
completed_at: 2026-12-30T00:03:27.6035736Z
reopened_at: null
deleted_at: null
---

Добавить триггеры, подбираемые предметы, двери/препятствия, чекпоинты, зоны боссов и точку эвакуации с событиями для логики, UI и аудио. Критерий: объекты описываются данными уровня, корректно восстанавливаются после смерти и не требуют специального кода для каждой карты.
