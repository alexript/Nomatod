---
schema: 1
id: SUB-01MB3AKXE9TCQKGS3YHJCB0VBC
kind: subtask
title: Интегрировать необязательную ветку босса и smoke
priority: 30
parent: TSK-01MB1KV8QY6R6KP514TNC91HKA
depends_on:
    - SUB-01MB3AKXE9TCQKGS3YHBWER5EM
    - SUB-01MB3AKXE9TCQKGS3YHETA0QJN
result: 'Relay Warden интегрирован в Biome2Encounter через data-driven BossZone; добавлен достижимый верхний обход без активации боя, общий CombatWorld, автоматическая выдача artifact.echo_coil и полный retry с пересозданием encounter/combat. Добавлены локализация, unit-тест и --boss2-smoke (реальный movement input, обход, три телеграфируемые фазы, награда, смерть/reset, 6 vector scenes). Проверки пройдены: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (278 тестов); --boss2-smoke; --biome2-enemies-smoke; --enemy-smoke; --vector-smoke. Коммит f1a2e4a feat: integrate optional biome two boss.'
created_at: 2026-12-30T11:15:57.0018052Z
updated_at: 2026-12-30T11:39:16.6031953Z
completed_at: 2026-12-30T11:39:16.6031953Z
reopened_at: null
deleted_at: null
---

Добавить BossZone в обходной ветке уровня 2, активацию боя, награду и полный retry, сохранив прямую эвакуацию без победы. Добавить --boss2-smoke: обход без боя, все фазы и телеграфы, награда после победы, смерть/reset и vector scenes.

<!-- tasking-decompose:fingerprint=fc170c38ae7620c0b038cc4c0fd601f329c6d81513b700908ca2588224d8dba9:index=2 -->
