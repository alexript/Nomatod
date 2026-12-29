---
schema: 1
id: TSK-01MB1KNC7HJCG50N1338P307W8
kind: task
title: Создать Rust workspace и базовую структуру проекта
priority: 10
parent: STO-01MB1KJV5M5DVP3KT9109EE7ME
result: 'Создан Rust workspace с бинарным пакетом nomatod и отдельной библиотекой syringa-p, подключённой к игре. Добавлены Cargo.lock, rust-toolchain.toml (Rust 1.101.0), MSRV 1.85, MIT LICENSE и точка входа. Проверки пройдены: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace; cargo run -p nomatod (вывод: Nomatod 0.1.0 powered by syringa-p).'
created_at: 2026-12-29T19:15:33.2336001Z
updated_at: 2026-12-29T19:40:55.6214543Z
completed_at: 2026-12-29T19:40:55.6214543Z
reopened_at: null
deleted_at: null
---

Создать пакет игры Nomatod и отдельный пакет-библиотеку syringa-p, добавить MIT LICENSE, базовые манифесты и точку входа. Зафиксировать поддерживаемые версии Rust и зависимости без готового игрового движка. Критерий: workspace собирается, библиотека подключается к игре, лицензия и состав пакетов явно оформлены.
