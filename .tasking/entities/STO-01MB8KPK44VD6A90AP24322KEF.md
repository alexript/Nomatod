---
schema: 1
id: STO-01MB8KPK44VD6A90AP24322KEF
kind: story
title: 03. Версионированные визуальные ресурсы и реестр
priority: 2020
parent: EPI-01MB8KNEKFS8YH42Q2YM3MX15X
created_at: 2027-01-01T12:30:54.0843778Z
updated_at: 2027-01-01T12:30:54.0843778Z
completed_at: null
reopened_at: null
deleted_at: null
---

Вынести весь визуал из Rust-литералов в текстовые ресурсы схемы 1 со стабильными ID: mesh, model, material, palette, rig, animation, effect, biome и manifest. Реализовать строгую валидацию, compile-time embedding и runtime загрузку из памяти по аналогии с аудиоресурсами. Готово, когда игра запускается без внешних content-файлов, ссылки и топология проверяются, а отсутствие растровых данных контролируется автоматически.
