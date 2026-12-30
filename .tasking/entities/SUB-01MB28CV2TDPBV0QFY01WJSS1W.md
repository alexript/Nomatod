---
schema: 1
id: SUB-01MB28CV2TDPBV0QFY01WJSS1W
kind: subtask
title: Создать JSON-каталог оружия и артефактов пяти уровней
priority: 20
parent: TSK-01MB1KV61WV2Q2XJZF7D5A0TZC
result: 'Создан JSON-каталог `crates/nomatod/content/artifacts.json`: 12 оружий, 24 артефакта, 24 записи совместимости и награды уровней 1–5. Добавлен `ArtifactCatalog` в `crates/nomatod/src/content/artifact_catalog.rs` с загрузкой, валидацией ссылок, фильтрацией по оператору и расчётом бюджета силы. Для каждого оператора к пятому уровню доступны стартовое оружие, альтернатива и два улучшения; модульные тесты проверяют размеры каталога, варианты и рост бюджета. Проверки пройдены: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (203 теста). Коммит: `114d302 feat: add five-level artifact catalog`.'
created_at: 2026-12-30T01:17:53.6269772Z
updated_at: 2026-12-30T01:21:59.9742953Z
completed_at: 2026-12-30T01:21:59.9742953Z
reopened_at: null
deleted_at: null
---

Добавить data-driven ArtifactCatalog с шестью стартовыми и альтернативными оружейными наборами, upgrades, compatibility и level_rewards. Качество 1–5 растёт по кампании, каждый уровень даёт находки, к пятому у каждого оператора минимум три эффективных варианта.

<!-- tasking-decompose:fingerprint=b762884d9979919c4d5f8394353a344a03dad0b6a7afc2f98623b1c985583a6b:index=0 -->
