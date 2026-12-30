---
schema: 1
id: SUB-01MB3CSZA7660CWQRDH2S926QA
kind: subtask
title: Реализовать механику босса уровня 4
priority: 30
parent: TSK-01MB1KV93R39GD4XMBFEDMF1EA
result: 'Реализован Forge Colossus с data-driven определением на 320 HP: три фазы с предпочтительными специализациями Arcane/Electric/Explosive, пониженным уроном остальных типов без иммунитета, melee, три рикошетных снаряда, пятилучевой залп и окно уязвимости, однократная награда artifact.adaptive_core и полный reset. Добавлены 3 unit-теста фаз, урона, рикошетов, награды, reset и artifact budget уровня 4. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (285 тестов); --biome4-enemies-smoke; --enemy-smoke. Коммит 3350d13 feat: add forge colossus boss mechanics.'
created_at: 2026-12-30T11:54:12.6795729Z
updated_at: 2026-12-30T12:03:40.3869973Z
completed_at: 2026-12-30T12:03:25.7478134Z
reopened_at: null
deleted_at: null
---

Реализовать data-driven механику второго уникального босса уровня 4: фазы, разные уязвимости к специализациям, награда и reset, unit-тесты.

<!-- tasking-decompose:fingerprint=59817fe39358a4cd179c154092e89f5e3d30e764130a5d7c2e7bfd0230887b9b:index=0 -->
