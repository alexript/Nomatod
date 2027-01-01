---
schema: 1
id: TSK-01MB8KRFKJ0CS017H5PQYYK9PA
kind: task
title: Оптимизировать mesh pipeline и выпустить движковый vertical slice smoke
priority: 2014
parent: STO-01MB8KPJ83NXX4XRYBA2KRJM65
created_at: 2027-01-01T12:31:56.0180461Z
updated_at: 2027-01-01T12:31:56.0180461Z
completed_at: null
reopened_at: null
deleted_at: null
---

Добавить кэш GPU mesh, батчинг/instancing повторяемых tiles и снарядов, ограниченные per-frame uploads, LOD без потери фирменного силуэта и метрики triangles/draw calls/uploads/memory. Собрать `--visual-pipeline-smoke` с объёмным персонажем, врагом, оружием, tile kit и эффектами; сохранять кадры/метрики вне git. Готово после повторного запуска без роста ресурсов, реального оконного просмотра и документированного baseline для цели 60 FPS при 1080p.
