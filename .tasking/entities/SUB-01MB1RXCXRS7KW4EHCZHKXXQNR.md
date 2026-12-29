---
schema: 1
id: SUB-01MB1RXCXRS7KW4EHCZHKXXQNR
kind: subtask
title: Реализовать игровые действия и сохранение привязок
priority: 10
parent: TSK-01MB1KRAC7C1Q18NKR7NXJF71P
depends_on:
    - SUB-01MB1RXCXRS7KW4EHCZGX1AKT3
result: 'Добавлен nomatod::controls с 13 Action для навигации, игрового процесса, меню, паузы и рестарта. ControlSettings объединяет клавиатуру, любой геймпад и мышь в action_state. ActionContext разрешает переиспользование South для Jump/Confirm; ConflictPolicy Reject/Replace обрабатывает конфликты только в одном контексте, Replace запрещён при удалении последнего источника. Мышь доступна только навигации/Confirm/Cancel. Реализованы defaults, reset_defaults, validate, JSON string/file load/save, создание родительского каталога и ошибки путей. Добавлены 6 unit-тестов: полнота defaults, одновременный ввод и контексты, reject/replace, ограничение мыши, round-trip/reset, отсутствие действия. Пройдены cargo fmt, Clippy -D warnings и cargo test --workspace (20 passed).'
created_at: 2026-12-29T20:47:18.9689758Z
updated_at: 2026-12-29T20:57:15.4961911Z
completed_at: 2026-12-29T20:57:15.4961911Z
reopened_at: null
deleted_at: null
---

В nomatod определить действия для всего игрового цикла, привязки клавиатуры/геймпада и необязательной мыши только для навигации. Реализовать переназначение, явную политику конфликтов, восстановление defaults и сохранение/загрузку настроек с валидацией. Добавить unit-тесты.

<!-- tasking-decompose:fingerprint=b89a61ccd1ac9ceb611c2fb71da4d41287e27568496856ef262bc98cf053bcea:index=1 -->
