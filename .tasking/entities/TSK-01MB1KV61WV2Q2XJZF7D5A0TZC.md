---
schema: 1
id: TSK-01MB1KV61WV2Q2XJZF7D5A0TZC
kind: task
title: Создать набор артефактов пяти уровней
priority: 20
parent: STO-01MB1KJW2WFSX1X7N3K2MT030D
depends_on:
    - TSK-01MB1KRCPVYTQWC4E6TFK76VAP
    - TSK-01MB1KRD03T2P9SGAHZ54BB7G6
    - TSK-01MB1KRD9AYM3C91KT9Y893TKQ
    - TSK-01MB1KRDKWZFR632346RV5BFW4
    - TSK-01MB1KRDXJFDNWEKVPF127CFFK
    - TSK-01MB1KRE7FEYXECCEA5H3GBJYE
    - TSK-01MB1KV3AFVXR05DJJP2QGF4EG
result: Набор артефактов пяти уровней реализован двумя коммитами. `114d302` добавляет data-driven каталог с 12 оружиями, 24 артефактами, совместимостью шести операторов и наградами уровней 1–5; `2300cbd` добавляет полную английскую локализацию и end-to-end `--artifact-catalog-smoke` с реальной экипировкой шести альтернатив, проверкой ранних наград и растущего power budget. Все критерии подзадач выполнены. Пройдены `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (203 теста) и `cargo run -p nomatod -- --artifact-catalog-smoke`.
created_at: 2026-12-29T19:18:43.5168101Z
updated_at: 2026-12-30T01:25:40.0502983Z
completed_at: 2026-12-30T01:25:32.69555Z
reopened_at: null
deleted_at: null
---

Спроектировать и добавить оружие и улучшения для всех шести специализаций с ростом качества и альтернативными сборками; распределить находки по текущему и предыдущим уровням. Критерий: на каждом уровне есть осмысленная находка, к пятому уровню каждый оператор имеет несколько совместимых вариантов, сила находок учтена в бюджете сложности.
