---
schema: 1
id: SUB-01MB37E6HKC53GZWAQT6SYWHFB
kind: subtask
title: Реализовать механики взаимодействия с геометрией биома 4
priority: 30
parent: TSK-01MB1KV808MQWYVY8FZQESSW0W
result: 'Добавлены biome4_enemies.json и Biome4EnemyCatalog/Biome4Enemy. Rammer делает dash и shockwave по контакту со стеной, Climber прыгает и выпускает вертикальный снаряд, Catapult обновляет ArcShell с гравитацией и CollisionWorld::move_body до контакта/таймера, Skater использует drop_through и мины с задержкой. Каталог валидирует HP<=130/damage<=22 и attack family; добавлен validate_biome4_levels. Шесть unit-тестов проверяют wall rebound/shockwave, вертикальное попадание, баллистику по полу, drop-through/мину и общие damage rules. Проверки: fmt/clippy, cargo test --workspace (263 теста), --enemy-smoke. Коммит f23cb8b.'
created_at: 2026-12-30T10:20:23.9878941Z
updated_at: 2026-12-30T10:35:10.5598669Z
completed_at: 2026-12-30T10:35:10.5598669Z
reopened_at: null
deleted_at: null
---

Добавить Rammer с рывком/отскоком и shockwave, Climber с прыжком и вертикальным снарядом, Catapult с баллистическими снарядами с гравитацией и коллизиями, Skater с drop-through и минами. Сделать комбинированные телеграфы читаемыми, силу согласовать с артефактами предыдущих уровней и покрыть fixed-tick тестами.

<!-- tasking-decompose:fingerprint=f3d918214d228cbc2286495ace10621e68f67e7757a19d5bb1a3e567a28bb618:index=0 -->
