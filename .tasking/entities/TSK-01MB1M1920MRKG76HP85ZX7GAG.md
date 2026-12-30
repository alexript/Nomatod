---
schema: 1
id: TSK-01MB1M1920MRKG76HP85ZX7GAG
kind: task
title: Сбалансировать операторов, артефакты и силу противников
priority: 20
parent: STO-01MB1KJXA5QV4PXD3A8XYZWHMN
depends_on:
    - TSK-01MB1KV61WV2Q2XJZF7D5A0TZC
    - TSK-01MB1KV9E99G0FZA5DTZ864N2N
    - TSK-01MB1KY6WV7Z83SGH25GDYSNSX
    - TSK-01MB1KY790YV9TEV7ZMS0YKE19
    - TSK-01MB1KY7M9MP6A16GPFZGSMWPQ
    - TSK-01MB1KY830TYBAGBRZ8PKS2WK8
    - TSK-01MB1KY8EASSFEEEH2P0BEEFMT
result: 'Построена и автоматически проверяется матрица баланса для пяти уровней и шести операторов. Mandatory threat растёт 274.4 → 380.5 → 584.2 → 637.0 → 869.0, необязательные боссы усиливаются 396.0 → 768.0. Для каждого оператора проверяются совместимые варианты, рост DPS итогового оружия минимум на 10% с учётом реального burst_count=3 и отсутствие доминирующей универсальной сборки: финальные шесть weapon ID различны, у каждого 4 совместимых варианта. По результатам проверки настроены Needle Carbine (automatic/9), Cluster Launcher (burst/11), Arc Welder (burst/12). --campaign-balance-smoke прошёл 24 маршрута операторов уровней 2–5 (4067 ticks), --level1-smoke подтвердил всех шести на уровне 1; inventory/artifact smoke также пройдены. Общие проверки: fmt, clippy -D warnings, cargo test --workspace (297 тестов). Коммит 2b6e709.'
created_at: 2026-12-29T19:22:03.2003609Z
updated_at: 2026-12-30T12:50:06.1824577Z
completed_at: 2026-12-30T12:50:06.1824577Z
reopened_at: null
deleted_at: null
---

Построить матрицу доступной силы по уровням и операторам, настроить HP/урон/темп encounters и боссов относительно артефактов текущего и предыдущих уровней. Проверить отсутствие обязательного оператора и доминирующей универсальной сборки. Критерий: сложность растёт от 1 к 5, профильные совместимости дают ощутимое преимущество, каждый уровень проходим всеми шестью при разумных повторных попытках.
