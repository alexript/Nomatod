---
schema: 1
id: SUB-01MB3QKN7SDEDT0QFPMYKW6ZDW
kind: subtask
title: Добавить независимый пример syringa-p и проверить границы
priority: 30
parent: TSK-01MB1M1D5YA16HWVERZSNSJ84P
depends_on:
    - SUB-01MB3QKN7SDEDT0QFPMSNB3X92
    - SUB-01MB3QKN7SDEDT0QFPMV50H6FW
result: 'Добавлен общий crate rustdoc и crates/syringa-p/examples/minimal.rs: использует публичные run_game/Game/window/vector/FM API, генерирует 256 сэмплов и реально представляет 3 vector-кадра перед выходом. Демонстрационные игровые compiled::relay/tundra удалены из syringa-p; sequencer unit/smoke используют локальные нейтральные Score. Добавлен tests/package_boundaries.rs, проверяющий manifest, src и examples на ссылки на игровой пакет. Проверки: cargo run -p syringa-p --example minimal; cargo run -p nomatod -- --sequencer-smoke; RUSTDOCFLAGS="-D warnings" cargo doc -p syringa-p --no-deps; cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (310 unit + 4 doc passed); cargo run -p nomatod -- --regression-smoke (33 scenarios). Коммит 75cf947 feat: package syringa-p as a reusable library.'
created_at: 2026-12-30T15:03:00.0895676Z
updated_at: 2026-12-30T15:34:36.0828472Z
completed_at: 2026-12-30T15:34:36.0828472Z
reopened_at: null
deleted_at: null
---

Добавить общий rustdoc syringa-p и минимальный example вне кода Nomatod, использующий опубликованные window/vector/audio API. Автоматически проверить отсутствие зависимости syringa-p от игрового контента, собрать и запустить пример, выполнить стандартные проверки workspace, зафиксировать результат коммитом.

<!-- tasking-decompose:fingerprint=cbe4c75a42e5391c143fe1f864def14068c4329a914789f484f25d67e60b11df:index=2 -->
