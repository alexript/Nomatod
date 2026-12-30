---
schema: 1
id: SUB-01MB3CSZA7660CWQRDH66YMMQ3
kind: subtask
title: Создать векторное исполнение босса уровня 4
priority: 30
parent: TSK-01MB1KV93R39GD4XMBFEDMF1EA
depends_on:
    - SUB-01MB3CSZA7660CWQRDH2S926QA
result: 'Создан процедурный векторный renderer Forge Colossus: уникальный силуэт печи, акценты специализаций, piston/rebound/radial фазы, телеграфы, реальные позиции и следы снарядов, индикация рикошета и окна уязвимости. Два geometry-теста подтверждают различия фаз, повторяемость и конечную тесселляцию в 1920x1080 и 900x600. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (287 тестов); --biome4-enemies-smoke; --vector-smoke. Коммит 5a2cb52 feat: render forge colossus phases.'
created_at: 2026-12-30T11:54:12.6795729Z
updated_at: 2026-12-30T12:07:05.9221613Z
completed_at: 2026-12-30T12:07:05.9221613Z
reopened_at: null
deleted_at: null
---

Создать уникальный векторный силуэт и процедурные телеграфы/анимации фаз без растров, geometry-тесты в двух разрешениях.

<!-- tasking-decompose:fingerprint=59817fe39358a4cd179c154092e89f5e3d30e764130a5d7c2e7bfd0230887b9b:index=1 -->
