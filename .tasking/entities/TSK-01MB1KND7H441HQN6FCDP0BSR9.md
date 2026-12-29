---
schema: 1
id: TSK-01MB1KND7H441HQN6FCDP0BSR9
kind: task
title: Реализовать игровой цикл и детерминированное время
priority: 10
parent: STO-01MB1KJVAZ0WN1Y7VE2JDYVYDS
depends_on:
    - TSK-01MB1KNCD0V4R75BZW6XQCXEGD
    - TSK-01MB1KNCWMF262RQNHW0M2S52M
created_at: 2026-12-29T19:15:34.2573609Z
updated_at: 2026-12-29T20:46:16.4147458Z
completed_at: 2026-12-29T20:46:16.4147458Z
reopened_at: null
deleted_at: null
---

Добавить fixed-step симуляцию, интерполяцию отрисовки, ограничение накопления лага, паузу при потере фокуса и конечный автомат состояний игры. Критерий: логика не зависит от FPS, длительная пауза не вызывает скачок симуляции, переходы состояний тестируются.
