---
schema: 1
id: SUB-01MB1RXCXRS7KW4EHCZGX1AKT3
kind: subtask
title: Реализовать нормализованный ввод и hot-plug в syringa-p
priority: 10
parent: TSK-01MB1KRAC7C1Q18NKR7NXJF71P
created_at: 2026-12-29T20:47:18.9689758Z
updated_at: 2026-12-29T20:47:18.9689758Z
completed_at: null
reopened_at: null
deleted_at: null
---

Добавить модуль input с платформенно-независимыми клавишами, кнопками/осями геймпада, ButtonState и InputSnapshot. Подключить события winit и gilrs, обеспечить одновременную клавиатуру/геймпад, JustPressed/JustReleased на один тик и безопасное отключение устройства. Добавить unit-тесты состояний и hot-plug.

<!-- tasking-decompose:fingerprint=b89a61ccd1ac9ceb611c2fb71da4d41287e27568496856ef262bc98cf053bcea:index=0 -->
