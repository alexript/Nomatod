---
schema: 1
id: TSK-01MB1KNCD0V4R75BZW6XQCXEGD
kind: task
title: Зафиксировать архитектуру игры и публичный API syringa-p
priority: 10
parent: STO-01MB1KJV5M5DVP3KT9109EE7ME
depends_on:
    - TSK-01MB1KNC7HJCG50N1338P307W8
created_at: 2026-12-29T19:15:33.4084692Z
updated_at: 2026-12-29T19:23:43.693059Z
completed_at: null
reopened_at: null
deleted_at: null
---

Описать границы reusable-движка и игрового кода, поток данных, игровые состояния, fixed timestep, системы сущностей/событий, рендеринг, аудио и ввод. Выбрать минимальные кроссплатформенные зависимости и способ изоляции платформенного кода. Критерий: по архитектурному решению можно независимо реализовывать подсистемы; syringa-p не зависит от контента и правил Nomatod.
