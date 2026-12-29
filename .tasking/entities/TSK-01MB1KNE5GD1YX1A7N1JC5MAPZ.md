---
schema: 1
id: TSK-01MB1KNE5GD1YX1A7N1JC5MAPZ
kind: task
title: Добавить сцены, слои и пакетную отрисовку примитивов
priority: 20
parent: STO-01MB1KJVHX514AE1C6VT8PM9YC
depends_on:
    - TSK-01MB1KNDYFW078P1XHPQDS309P
created_at: 2026-12-29T19:15:35.2164967Z
updated_at: 2026-12-29T19:23:51.1559905Z
completed_at: null
reopened_at: null
deleted_at: null
---

Реализовать дерево/список векторных объектов, трансформации, цвет, порядок слоёв, culling и объединение draw calls; разделить world, background, VFX и UI. Критерий: сложная сцена сохраняет заданный порядок и приемлемую производительность, статичная геометрия не перестраивается каждый кадр без необходимости.
