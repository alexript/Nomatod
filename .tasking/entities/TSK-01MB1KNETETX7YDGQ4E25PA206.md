---
schema: 1
id: TSK-01MB1KNETETX7YDGQ4E25PA206
kind: task
title: Реализовать игровую камеру и параллакс
priority: 20
parent: STO-01MB1KJVHX514AE1C6VT8PM9YC
depends_on:
    - TSK-01MB1KNE5GD1YX1A7N1JC5MAPZ
result: 'Игровая камера и параллакс завершены двумя подзадачами. Коммит 91c1aa7: fixed-dt следование с разными горизонтальными/вертикальными rates, velocity look-ahead, aspect-aware clamp к Level Aabb, маленькая карта, resize, seedable bounded/decaying screen shake с intensity/disable и повторным clamp итогового центра. Коммит 051d94a: три слоя повторяемой векторной параллакс-геометрии по DOC-01MB1TTCTZ8JMP3TX20P23GRKE и --camera-smoke. Реальный сценарий прошёл движение к обеим границам без пустоты, look-ahead, resize и включение/выключение тряски. Все стандартные проверки и 165 тестов прошли.'
created_at: 2026-12-29T19:15:35.8869716Z
updated_at: 2026-12-29T23:52:36.0424654Z
completed_at: 2026-12-29T23:52:26.8527673Z
reopened_at: null
deleted_at: null
---

Добавить следование, ограничения картой, look-ahead, плавные переходы, screen shake и многослойный векторный параллакс. Критерий: камера не показывает пустоту за границами уровня, сохраняет управляемость при движении и поддерживает настройку/отключение тряски.
