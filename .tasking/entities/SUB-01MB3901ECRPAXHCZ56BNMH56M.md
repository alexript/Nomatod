---
schema: 1
id: SUB-01MB3901ECRPAXHCZ56BNMH56M
kind: subtask
title: Создать векторные силуэты и телеграфы биома 5
priority: 30
parent: TSK-01MB1KV8CPEVFMKR7E4E7T4B8P
result: 'Добавлен Biome5Visual с четырьмя уникальными силуэтами и детерминированными анимациями. Aegis/Nullifier имеют направленные щиты и фазовые дубликаты, Overlord — dash afterimages и трещины перехода фазы, Harbinger — орбитальные узлы, радиальные кольца и 6 сегментов уязвимого окна. Состояния Telegraph/Attack/Hurt/Dead поддержаны без растров. Три теста проверяют уникальность mesh-сигнатур, тесселляцию атак в двух разрешениях и повторяемость vulnerability window. Проверки: fmt/clippy, cargo test --workspace (273 теста), --enemy-smoke и --vector-smoke. Коммит fbc61df.'
created_at: 2026-12-30T10:47:37.1648982Z
updated_at: 2026-12-30T11:06:42.916191Z
completed_at: 2026-12-30T11:06:42.916191Z
reopened_at: null
deleted_at: null
---

Добавить уникальные силуэты Aegis, Nullifier, Overlord и Harbinger, направленные щиты, фазовые дубликаты, переходы фаз здоровья, радиальные залпы и индикатор уязвимого окна без растров. Проверить уникальность и тесселляцию состояний в двух разрешениях.

<!-- tasking-decompose:fingerprint=1083b71e5ef1f8424ffdd7b4ddf8b33bc436f5ce7a85cc613114f4c26e27d153:index=1 -->
