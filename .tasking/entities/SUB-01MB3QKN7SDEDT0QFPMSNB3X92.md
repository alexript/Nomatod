---
schema: 1
id: SUB-01MB3QKN7SDEDT0QFPMSNB3X92
kind: subtask
title: Задокументировать платформенные API syringa-p
priority: 30
parent: TSK-01MB1M1D5YA16HWVERZSNSJ84P
result: 'Добавлен rustdoc для app/window, Game/run_game, FixedClock и Input/InputSnapshot: жизненный цикл, fixed-tick контракт, pause/catch-up, edge transitions, hot-plug и synthetic input. Поведение не изменено (155 строк документации). Проверки: RUSTDOCFLAGS="-D warnings" cargo doc -p syringa-p --no-deps; cargo test -p syringa-p --doc (2 passed); cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (309 unit + 2 doc passed). Коммит 030f72e docs: define syringa-p platform API contracts.'
created_at: 2026-12-30T15:03:00.0895676Z
updated_at: 2026-12-30T15:12:06.5720512Z
completed_at: 2026-12-30T15:12:06.5720512Z
reopened_at: null
deleted_at: null
---

Задокументировать app/window, fixed time и input, назначение модулей, основные публичные типы и методы без изменения поведения. Проверить rustdoc, примеры API и unit-тесты, зафиксировать результат коммитом.

<!-- tasking-decompose:fingerprint=cbe4c75a42e5391c143fe1f864def14068c4329a914789f484f25d67e60b11df:index=0 -->
