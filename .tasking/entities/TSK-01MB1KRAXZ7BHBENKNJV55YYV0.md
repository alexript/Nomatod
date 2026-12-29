---
schema: 1
id: TSK-01MB1KRAXZ7BHBENKNJV55YYV0
kind: task
title: Реализовать коллизии и платформенную геометрию
priority: 10
parent: STO-01MB1KJVRZKP83EVAAPV3JXMXZ
depends_on:
    - TSK-01MB1KND7H441HQN6FCDP0BSR9
result: 'Коллизии и платформенная геометрия реализованы двумя подзадачами. Коммиты: 8fef85c (swept-AABB solids/tiles/hazards, скольжение и защита от туннелирования) и 0bb075f (KinematicCharacter, one-way, moving platforms, riding и grounded). Персонаж и противники используют один контроллер. Двенадцать новых тестов покрывают стены/пол/потолок/углы, высокие скорости, hazard за стеной, one-way снизу/сверху, drop-through, moving platform и пять level-like сценариев. Все 26 unit-тестов workspace, Clippy и форматирование прошли.'
created_at: 2026-12-29T19:17:10.2070353Z
updated_at: 2026-12-29T21:09:52.9049859Z
completed_at: 2026-12-29T21:09:36.8959502Z
reopened_at: null
deleted_at: null
---

Добавить твёрдые тайлы/формы, односторонние и движущиеся платформы, склоны при необходимости дизайна, опасные зоны и надёжное разрешение столкновений без туннелирования. Критерий: персонаж и противники корректно взаимодействуют со всеми типами геометрии пяти уровней, включая граничные случаи.
