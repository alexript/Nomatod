---
schema: 1
id: TSK-01MB1KRBSS9K6BVANS1JDZB2A1
kind: task
title: Собрать тестовую комнату вертикального среза
priority: 10
parent: STO-01MB1KJVRZKP83EVAAPV3JXMXZ
depends_on:
    - TSK-01MB1KNDYFW078P1XHPQDS309P
    - TSK-01MB1KRAC7C1Q18NKR7NXJF71P
    - TSK-01MB1KRAN58FXC5R8BTNWRMA3Q
    - TSK-01MB1KRAXZ7BHBENKNJV55YYV0
    - TSK-01MB1KRB73ZAP6J2TM02QEB79P
    - TSK-01MB1KRBGZYSJ6YH3QHY2GKTJV
    - TSK-01MB1KRCPVYTQWC4E6TFK76VAP
    - TSK-01MB1KV5DB7PRVRX84KHBZKMN8
    - TSK-01MB1KV6PESRSW1CY9GJH2GBTZ
    - TSK-01MB1KY3R9MH09TD9ZY08RF4FD
result: 'Тестовая комната вертикального среза собрана и закрыта по двум подзадачам. `91cd7ce` добавляет проходимую JSON-комнату и единый runtime для движения, коллизий, боя, Skitter, артефакта, урона, смерти/retry и эвакуации. `6e36fc8` добавляет сквозной регрессионный `--vertical-slice-smoke`: реальные keyboard/gamepad bindings, первая смертельная попытка и restart, затем уничтожение врага, экипировка и эвакуация за 964 ticks; sparse/dense render schedules дают идентичный результат. Все критерии выполнены. Пройдены fmt, Clippy `-D warnings`, `cargo test --workspace` (206 тестов) и пользовательский smoke.'
created_at: 2026-12-29T19:17:11.0975233Z
updated_at: 2026-12-30T01:45:26.8286709Z
completed_at: 2026-12-30T01:45:17.5353906Z
reopened_at: null
deleted_at: null
---

Создать небольшую проходимую сцену для проверки ввода, движения, коллизий, боя, врага, артефакта, урона, смерти и эвакуации. Критерий: сценарий от запуска до эвакуации работает с клавиатурой и геймпадом и служит регрессионным стендом перед наполнением пяти уровней.
