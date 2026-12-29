---
schema: 1
id: TSK-01MB1KNCQADKPN9D07VKET3M46
kind: task
title: Настроить качество кода и кроссплатформенный CI
priority: 20
parent: STO-01MB1KJV5M5DVP3KT9109EE7ME
depends_on:
    - TSK-01MB1KNC7HJCG50N1338P307W8
result: Добавлен .github/workflows/ci.yml (коммит 8a166b2) с push/pull_request triggers и matrix windows-latest/ubuntu-latest/macos-latest, fail-fast=false. Каждый runner выполняет cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace и cargo build --workspace на Rust 1.101.0; ошибки любого шага блокируют job. Ubuntu устанавливает ALSA/udev/Wayland/X11/xkbcommon зависимости. Кэш Rust и pinned toolchain настроены. Идентичный набор команд локально прошёл на Windows (94 tests). Удалённый GitHub Actions run не запускался; actionlint в среде отсутствует.
created_at: 2026-12-29T19:15:33.7381836Z
updated_at: 2026-12-29T22:29:02.2172388Z
completed_at: 2026-12-29T22:29:02.2172388Z
reopened_at: null
deleted_at: null
---

Настроить форматирование, Clippy, unit-тесты и сборку workspace для Windows, Linux и macOS; определить единые команды проверки. Критерий: CI запускается на трёх ОС, ошибки компиляции, форматирования и базовые тесты блокируют интеграцию.
