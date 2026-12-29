---
schema: 1
id: SUB-01MB1RXCXRS7KW4EHCZJ4N7H99
kind: subtask
title: Интегрировать ввод в игровой цикл и smoke
priority: 10
parent: TSK-01MB1KRAC7C1Q18NKR7NXJF71P
depends_on:
    - SUB-01MB1RXCXRS7KW4EHCZHKXXQNR
created_at: 2026-12-29T20:47:18.9689758Z
updated_at: 2026-12-29T20:47:18.9689758Z
completed_at: null
reopened_at: null
deleted_at: null
---

Передавать InputSnapshot в Game::update, сохранять ввод при hot-plug и добавить сквозной smoke последовательности меню/выбора/уровня/паузы/результата с клавиатурными и геймпадными событиями без мыши. Проверить сохранение настроек реальным запуском.

<!-- tasking-decompose:fingerprint=b89a61ccd1ac9ceb611c2fb71da4d41287e27568496856ef262bc98cf053bcea:index=2 -->
