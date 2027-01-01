---
schema: 1
id: TSK-01MB8KYYDK6AV5EK0SGXM6CZNJ
kind: task
title: Удалить старый production визуал и перевести тесты на ресурсные контракты
priority: 2070
parent: STO-01MB8KPVA1KYE0RQHV8KZRBRQ5
depends_on:
    - TSK-01MB8KRAYPW65BKXCYHWSRQ1MF
created_at: 2027-01-01T12:35:27.7957823Z
updated_at: 2027-01-01T12:38:36.099395Z
completed_at: null
reopened_at: null
deleted_at: null
---

После миграции всех групп удалить старые hardcoded модели, локальные палитры и дублирующие `*_visual.rs`/устаревший Rig draw-path; оставить векторный renderer только для UI, диагностики и легитимных векторных эффектов. Переписать тесты непустой триангуляции на manifest coverage, mesh/topology, ресурсные клипы, sockets, состояния и реальные кадры; обновить затронутые комментарии/AGENTS. Готово поиском отсутствия старого production-пути, успешными `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` и `cargo test --workspace`.
