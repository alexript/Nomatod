---
schema: 1
id: TSK-01MB1KNECBR8KAZD4EY85B1S6P
kind: task
title: Реализовать векторную анимацию персонажей
priority: 20
parent: STO-01MB1KJVHX514AE1C6VT8PM9YC
depends_on:
    - TSK-01MB1KNDRSX95B20P80JYCY9NR
    - TSK-01MB1KNE5GD1YX1A7N1JC5MAPZ
result: 'Векторная анимация персонажей реализована двумя подзадачами по DOC-01MB1TTCTZ8JMP3TX20P23GRKE. Коммиты: b601924 (hierarchical Rig, key poses, fixed-tick clips, crossfade, loops и events) и 5bf3b42 (шесть профилей пластики, game-state CharacterAnimation и animation smoke). Sprite sheets и покадровые изображения отсутствуют. Семь новых тестов покрывают иерархию, интерполяцию, события, crossfade, профили и детерминизм. Реальный smoke отрисовал шесть ригов с run/jump/attack/hit; все 130 unit-тестов и стандартные проверки прошли.'
created_at: 2026-12-29T19:15:35.4352998Z
updated_at: 2026-12-29T23:07:11.5407711Z
completed_at: 2026-12-29T23:06:51.5748133Z
reopened_at: null
deleted_at: null
---

Добавить параметрические/иерархические риги, ключевые позы, переходы и события анимации для походки, жестов, атак и получения урона. Критерий: анимации управляются игровым состоянием, не используют покадровые картинки и позволяют выразить индивидуальную пластику каждого оператора.
