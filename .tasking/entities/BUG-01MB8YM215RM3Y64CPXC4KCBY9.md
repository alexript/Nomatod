---
schema: 1
id: BUG-01MB8YM215RM3Y64CPXC4KCBY9
kind: bug
title: Принять Overview audio worker полными проверками
priority: 30
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
depends_on:
    - BUG-01MB8YM215RM3Y64CPXAS3PSAG
created_at: 2027-01-01T15:41:45.3816275Z
updated_at: 2027-01-01T15:41:45.3816275Z
completed_at: null
reopened_at: null
deleted_at: null
---

Финальная часть BUG-01MB8XWK7WN5DH938HK9S7927M, зависит от интеграции. Прогнать реальный native Overview stress до/после и зафиксировать 0 underrun/repeats, корректный tempo и актуальные визуализации без backlog. Проверить отсутствие data races, второго wgpu device и неограниченных очередей; ресурсы CARGO_BUILD_JOBS<=2, последовательные сборки. Выполнить cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace и соответствующие editor/game smoke. Исправить найденные в рамках задачи регрессии, обновить документацию при необходимости, коммит и итоговые пути к target-отчётам.

<!-- tasking-decompose:fingerprint=5429adfe825e9edcaf49b24509dd108f427d97f790ffb16884c153a1af85b41d:index=2 -->
