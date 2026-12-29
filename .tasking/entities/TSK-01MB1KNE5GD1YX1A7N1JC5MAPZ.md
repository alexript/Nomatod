---
schema: 1
id: TSK-01MB1KNE5GD1YX1A7N1JC5MAPZ
kind: task
title: Добавить сцены, слои и пакетную отрисовку примитивов
priority: 20
parent: STO-01MB1KJVHX514AE1C6VT8PM9YC
depends_on:
    - TSK-01MB1KNDYFW078P1XHPQDS309P
result: 'Добавлен graphics::layers с Layer Background/World/Vfx/Ui, SceneObjectId, LayeredScene и BatchedScene/BatchStats. Объекты хранят path/transform/paint/bounds и cached VectorMesh; build соблюдает layer+insertion order, выполняет visibility/camera culling, перестраивает только dirty objects и объединяет видимые meshes в один batch/draw_call. set_transform/set_paint инвалидируют один объект. VectorPath::bounds включает control points, stroke width учитывается. Renderer::render_batch принимает cached mesh без повторной tessellation; render_scene/refactor сохраняет прежний путь. Добавлены 4 unit-теста: order, culling, cache reuse/single rebuild, stroke bounds. Пройдены fmt, Clippy -D warnings, cargo test --workspace (110 passed) и vector GPU smoke.'
created_at: 2026-12-29T19:15:35.2164967Z
updated_at: 2026-12-29T22:45:38.137928Z
completed_at: 2026-12-29T22:45:38.137928Z
reopened_at: null
deleted_at: null
---

Реализовать дерево/список векторных объектов, трансформации, цвет, порядок слоёв, culling и объединение draw calls; разделить world, background, VFX и UI. Критерий: сложная сцена сохраняет заданный порядок и приемлемую производительность, статичная геометрия не перестраивается каждый кадр без необходимости.
