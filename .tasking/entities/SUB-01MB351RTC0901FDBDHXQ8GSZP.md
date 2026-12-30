---
schema: 1
id: SUB-01MB351RTC0901FDBDHXQ8GSZP
kind: subtask
title: Создать векторные силуэты и анимации биома 2
priority: 30
parent: TSK-01MB1KV7BHCPER0W7702ZX7QH9
result: 'Добавлен Biome2Visual с четырьмя уникальными силуэтами и детерминированными процедурными анимациями. Charger имеет стрелки рывка и afterimages, Mortar — pods/barrels и три кольца залпа, Drifter — pulsing shards и фазовые дубликаты, MineLayer — moving rack и мины с кольцом и 8 делениями таймера. Telegraph/Attack/Hurt/Dead и движение поддержаны без растров и зависимости только от цвета. Три теста проверяют уникальность mesh-сигнатур, тесселляцию всех атак в двух разрешениях, mine timer/phase geometry и повторяемость. Проверки: fmt/clippy, cargo test --workspace (250 тестов), --enemy-smoke и --vector-smoke. Коммит 7c9483a.'
created_at: 2026-12-30T09:38:39.5640521Z
updated_at: 2026-12-30T09:50:25.9161501Z
completed_at: 2026-12-30T09:50:25.9161501Z
reopened_at: null
deleted_at: null
---

Добавить различимые векторные силуэты и процедурные анимации Charger, Mortar, Drifter и MineLayer по единому стилю. Показать рывок, область залпа, фазовый сдвиг и таймер мин геометрией без цвета и растров; проверить уникальность и тесселляцию всех состояний в двух разрешениях.

<!-- tasking-decompose:fingerprint=2a760ac9f76733f8d044d3a10b08df4ff966f52bd856d214d59a57961738e690:index=1 -->
