---
schema: 1
id: TSK-01MB1KY7M9MP6A16GPFZGSMWPQ
kind: task
title: Построить и наполнить уровень 3
priority: 30
parent: STO-01MB1KJWGS2V4FN6RDT4847M2T
depends_on:
    - TSK-01MB1KV7NT50PTAJFGXZHVJVCH
    - TSK-01MB1KY790YV9TEV7ZMS0YKE19
result: 'Уровень 3 завершён: четыре уникальных архетипа, комбинированный encounter, checkpoint, нижний маршрут с Shaped Charge и доступный верхний маршрут с Arc Prism. Biome3Encounter теперь обрабатывает реальные interactions, награды и эвакуацию. validate_level3_content проверяет уникальность, маршруты, checkpoint и заметный прирост совместимых артефактов; --level3-smoke прошёл оба маршрута всеми шестью операторами за 1992 fixed-tick input ticks с раздельными наборами наград. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (282 теста); --level3-smoke; --biome3-enemies-smoke; --enemy-smoke; --vector-smoke. Коммит eb488a4 feat: complete biome three routes and rewards.'
created_at: 2026-12-29T19:20:23.4335135Z
updated_at: 2026-12-30T11:53:31.7329745Z
completed_at: 2026-12-30T11:53:31.7329745Z
reopened_at: null
deleted_at: null
---

Создать третий биом с комбинированными encounters, четырьмя уникальными и не более чем двумя общими врагами, находками и маршрутами, выгодными разным специализациям. Критерий: все операторы могут завершить уровень, выбор совместимых артефактов заметно влияет на эффективность, порог уникальности соблюдён.
