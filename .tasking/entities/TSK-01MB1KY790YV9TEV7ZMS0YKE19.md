---
schema: 1
id: TSK-01MB1KY790YV9TEV7ZMS0YKE19
kind: task
title: Построить и наполнить уровень 2
priority: 30
parent: STO-01MB1KJWGS2V4FN6RDT4847M2T
depends_on:
    - TSK-01MB1KV7BHCPER0W7702ZX7QH9
    - TSK-01MB1KV8QY6R6KP514TNC91HKA
    - TSK-01MB1KY6WV7Z83SGH25GDYSNSX
result: 'Уровень 2 завершён и проверен как целостный маршрут: четыре уникальных архетипа, Stabilizer и растущий artifact budget, необязательный Relay Warden и эвакуация без победы. Добавлены validate_level2_content и --level2-smoke; прямой путь и верхний обход пройдены реальным fixed-tick движением всех шести операторов (1992 input ticks), обходная one-way платформа приведена к доступной для минимального прыжка высоте. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (280 тестов); --level2-smoke; --boss2-smoke; --biome2-enemies-smoke. Коммит 180376f feat: validate biome two routes for all operators.'
created_at: 2026-12-29T19:20:23.0721257Z
updated_at: 2026-12-30T11:45:50.2963927Z
completed_at: 2026-12-30T11:45:50.2963927Z
reopened_at: null
deleted_at: null
---

Создать второй биом с новым пространственным испытанием, четырьмя уникальными и не более чем двумя общими врагами, артефактами и необязательным боссом в середине ответвления. Критерий: основной путь и обход босса проходимы всеми операторами, сложность учитывает находки уровня 1, эвакуация не требует победы над боссом.
