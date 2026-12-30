---
schema: 1
id: TSK-01MB1KY830TYBAGBRZ8PKS2WK8
kind: task
title: Построить и наполнить уровень 4
priority: 30
parent: STO-01MB1KJWGS2V4FN6RDT4847M2T
depends_on:
    - TSK-01MB1KV808MQWYVY8FZQESSW0W
    - TSK-01MB1KV93R39GD4XMBFEDMF1EA
    - TSK-01MB1KY7M9MP6A16GPFZGSMWPQ
result: 'Уровень 4 завершён и проверен целостно: усложнённая rebound-геометрия, четыре уникальных архетипа, Arc Welder как основная находка, checkpoint и необязательный Forge Colossus. Добавлены validate_level4_content и --level4-smoke; прямой и верхний обходной маршруты пройдены реальным fixed-tick движением всех шести операторов (2158 input ticks), включая минимальный прыжок Tessa. Обе ветки сохраняют Arc Welder и эвакуацию без победы, обход не активирует босса; сложность и награды проверены относительно artifact budget уровня 4. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (290 тестов); --level4-smoke; --boss4-smoke; --biome4-enemies-smoke. Коммит a2a4863 feat: validate biome four routes for all operators.'
created_at: 2026-12-29T19:20:23.9041271Z
updated_at: 2026-12-30T12:19:56.2380188Z
completed_at: 2026-12-30T12:19:56.2380188Z
reopened_at: null
deleted_at: null
---

Создать четвёртый биом с усложнённой геометрией, четырьмя уникальными и не более чем двумя общими врагами, необязательным боссом и ценной находкой. Критерий: есть проверенный путь эвакуации без боя для каждого оператора, сложность согласована с доступным арсеналом, обходной маршрут не нарушает последовательность прогресса.
