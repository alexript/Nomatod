---
schema: 1
id: TSK-01MB1KY8EASSFEEEH2P0BEEFMT
kind: task
title: Построить и наполнить уровень 5
priority: 30
parent: STO-01MB1KJWGS2V4FN6RDT4847M2T
depends_on:
    - TSK-01MB1KV8CPEVFMKR7E4E7T4B8P
    - TSK-01MB1KY830TYBAGBRZ8PKS2WK8
result: 'Финальный уровень 5 завершён: кульминационный encounter с четырьмя уникальными архетипами, checkpoint, Field Kit качества 5 и эвакуация бригады. Biome5Encounter обрабатывает реальные interactions и награды; validate_level5_content проверяет уникальность, финальный artifact budget и наличие вариантов экипировки у каждого оператора. --level5-smoke прошёл маршрут всеми шестью операторами (996 input ticks) и подтвердил переход пяти последовательно завершённых уровней в CampaignComplete. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (292 теста); --level5-smoke; --biome5-enemies-smoke; --campaign-flow-smoke. Коммит f90b2e9 feat: complete final biome evacuation flow.'
created_at: 2026-12-29T19:20:24.2663338Z
updated_at: 2026-12-30T12:25:50.7414836Z
completed_at: 2026-12-30T12:25:50.7414836Z
reopened_at: null
deleted_at: null
---

Создать финальный маршрут прототипа с кульминационными encounters, четырьмя уникальными и не более чем двумя общими врагами, последними артефактами и точкой эвакуации бригады. Критерий: уровень проходится каждым оператором с разумной подготовкой, даёт финальный экран прототипа и обеспечивает наивысшую сложность без обязательной конкретной сборки.
