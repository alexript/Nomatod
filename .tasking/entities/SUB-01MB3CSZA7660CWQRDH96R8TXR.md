---
schema: 1
id: SUB-01MB3CSZA7660CWQRDH96R8TXR
kind: subtask
title: Интегрировать босса уровня 4 и smoke
priority: 30
parent: TSK-01MB1KV93R39GD4XMBFEDMF1EA
depends_on:
    - SUB-01MB3CSZA7660CWQRDH2S926QA
    - SUB-01MB3CSZA7660CWQRDH66YMMQ3
result: 'Forge Colossus интегрирован в Biome4Encounter через data-driven BossZone: активация в обходной ветке, общий CombatWorld, автоматическая награда artifact.adaptive_core и retry с полным пересозданием encounter/combat. Добавлены проходимые наземный и верхний маршруты, локализация, unit-тест и --boss4-smoke: реальный обход без активации, общий combat target, 75%/150% урона специализаций, три телеграфируемые фазы, рикошеты, награда, смерть/reset и 6 vector scenes. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (288 тестов); --boss4-smoke; --biome4-enemies-smoke; --enemy-smoke; --vector-smoke. Коммит 7211e81 feat: integrate optional biome four boss.'
created_at: 2026-12-30T11:54:12.6795729Z
updated_at: 2026-12-30T12:14:00.5141154Z
completed_at: 2026-12-30T12:14:00.5141154Z
reopened_at: null
deleted_at: null
---

Интегрировать BossZone в обходную ветку biome4_level, общий CombatWorld, награду и полный retry; добавить --boss4-smoke с обходом без боя, фазами, специализациями, наградой и смертью/reset.

<!-- tasking-decompose:fingerprint=59817fe39358a4cd179c154092e89f5e3d30e764130a5d7c2e7bfd0230887b9b:index=2 -->
