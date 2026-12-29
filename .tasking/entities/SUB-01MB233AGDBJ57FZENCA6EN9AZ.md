---
schema: 1
id: SUB-01MB233AGDBJ57FZENCA6EN9AZ
kind: subtask
title: Добавить векторный параллакс и camera smoke
priority: 20
parent: TSK-01MB1KNETETX7YDGQ4E25PA206
depends_on:
    - SUB-01MB233AGDBJ57FZENC7RKEEBY
result: Добавлены ParallaxScene и --camera-smoke, коммит 051d94a. До трёх ParallaxLayer имеют разные XY factors и повторяемые векторные path/paint tile-команды; диапазон tiles вычисляется из camera center, aspect/world_height и parallax shift, покрывая viewport на границах. Соответствует DOC-01MB1TTCTZ8JMP3TX20P23GRKE (до трёх слоёв, инженерные линии/кольца, без изображений). Три теста проверяют лимит слоёв, разные offsets и bounds/tessellation. Реальный wgpu smoke прошёл follow/look-ahead, обе границы 40x20 без violations, три слоя, resize, shake enable/disable/intensity и finite meshes. Стандартные проверки прошли, 165 тестов.
created_at: 2026-12-29T23:45:18.8617425Z
updated_at: 2026-12-29T23:52:26.8527673Z
completed_at: 2026-12-29T23:52:26.8527673Z
reopened_at: null
deleted_at: null
---

Создать до трёх слоёв векторного параллакса по DOC-01MB1TTCTZ8JMP3TX20P23GRKE с разными коэффициентами и покрытием viewport на границах. Добавить --camera-smoke с реальным движением, look-ahead, resize, включением/отключением shake и проверкой ограничений камеры.

<!-- tasking-decompose:fingerprint=cb061396e6f9c4b1257bc212200b1a052058cafa72638a86a3a63f292d78e7a8:index=1 -->
