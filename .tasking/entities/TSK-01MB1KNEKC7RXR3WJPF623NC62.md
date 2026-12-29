---
schema: 1
id: TSK-01MB1KNEKC7RXR3WJPF623NC62
kind: task
title: Реализовать частицы, фильтры и тени реального времени
priority: 20
parent: STO-01MB1KJVHX514AE1C6VT8PM9YC
depends_on:
    - TSK-01MB1KNDRSX95B20P80JYCY9NR
    - TSK-01MB1KNE5GD1YX1A7N1JC5MAPZ
result: 'Задача завершена тремя подзадачами по DOC-01MB1TTCTZ8JMP3TX20P23GRKE. Коммиты: fbc9148 — fixed-tick векторные частицы/эмиттеры, seedable visual RNG, профили выстрелов/взрывов/попаданий/окружения/telegraph, world/UI лимиты 512/128 и intensity/reduced motion; 915a38d — wgpu screen-space post-process (ограниченный glow, saturation, vignette, bypass, resize/reduced) и runtime contact/projected shadows; 2637c31 — интеграционный --effects-smoke. Эффекты вычисляются в реальном времени из векторной геометрии и GPU source texture, baked игровых изображений нет. Реальный smoke подтвердил пределы 512/128, dropped handling, telegraphs при нулевой интенсивности, смену фильтров/байпас, динамические тени и resize. Все стандартные проверки и 156 тестов прошли.'
created_at: 2026-12-29T19:15:35.6604774Z
updated_at: 2026-12-29T23:44:41.5514962Z
completed_at: 2026-12-29T23:44:27.3344826Z
reopened_at: null
deleted_at: null
---

Добавить векторные частицы, эмиттеры, screen-space фильтры и динамические тени для выстрелов, взрывов, попаданий и окружения; параметры эффектов настраиваются во время выполнения. Критерий: эффекты генерируются/накладываются в реальном времени, не запекаются в изображения, имеют ограничения нагрузки и отключаемую интенсивность.
