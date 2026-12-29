---
schema: 1
id: SUB-01MB1RXCXRS7KW4EHCZGX1AKT3
kind: subtask
title: Реализовать нормализованный ввод и hot-plug в syringa-p
priority: 10
parent: TSK-01MB1KRAC7C1Q18NKR7NXJF71P
result: 'Добавлен syringa_p::input и gilrs 0.11.2. Публичные сериализуемые Key/GamepadId/GamepadButton/GamepadAxis/MouseButton не раскрывают winit/gilrs типы. Input нормализует winit KeyEvent/MouseButton и gilrs Connected/Disconnected/Dropped/Button/Axis события; InputSnapshot выдаёт ButtonState и оси по конкретному или любому геймпаду. JustPressed/JustReleased очищаются после одного snapshot; repeat не перезапускает transition. Disconnect отдаёт JustReleased, очищает оси и удаляет устройство на следующем snapshot. Значения осей finite/clamped [-1,1]. Добавлены 5 unit-тестов: клавиатурные переходы, repeat, одновременная клавиатура+геймпад, hot-plug и оси. Пройдены cargo fmt, Clippy -D warnings и cargo test --workspace (14 passed).'
created_at: 2026-12-29T20:47:18.9689758Z
updated_at: 2026-12-29T20:54:23.4527497Z
completed_at: 2026-12-29T20:54:23.4527497Z
reopened_at: null
deleted_at: null
---

Добавить модуль input с платформенно-независимыми клавишами, кнопками/осями геймпада, ButtonState и InputSnapshot. Подключить события winit и gilrs, обеспечить одновременную клавиатуру/геймпад, JustPressed/JustReleased на один тик и безопасное отключение устройства. Добавить unit-тесты состояний и hot-plug.

<!-- tasking-decompose:fingerprint=b89a61ccd1ac9ceb611c2fb71da4d41287e27568496856ef262bc98cf053bcea:index=0 -->
