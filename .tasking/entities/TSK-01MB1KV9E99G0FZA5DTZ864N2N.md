---
schema: 1
id: TSK-01MB1KV9E99G0FZA5DTZ864N2N
kind: task
title: Добавить валидатор уникальности и сложности врагов
priority: 20
parent: STO-01MB1KJW99M4BN5A4440KBDW3D
depends_on:
    - TSK-01MB1KNCHK3SCWG50R1XNNSJGF
    - TSK-01MB1KY3R9MH09TD9ZY08RF4FD
    - TSK-01MB1KY6WV7Z83SGH25GDYSNSX
    - TSK-01MB1KY790YV9TEV7ZMS0YKE19
    - TSK-01MB1KY7M9MP6A16GPFZGSMWPQ
    - TSK-01MB1KY830TYBAGBRZ8PKS2WK8
    - TSK-01MB1KY8EASSFEEEH2P0BEEFMT
result: 'Добавлен общий data-driven валидатор уникальности и сложности для пяти уровней. Каталог enemy_behaviors.json содержит 24 явных behavior ID, включая боссов; эксклюзивные типы с одинаковым поведением отклоняются как косметические псевдоуникальные. Проверяются ссылки, unique/total >= 0.60, рост artifact power, health/attack budgets и сопротивления 0.25–2.0 без иммунитета. Биомы 3 и 5 используют те же данные множителей в реальном бою. --campaign-enemies-smoke выводит отчёт: 80%, 100%, 100%, 100%, 100%; negative threshold scenario и unit-тесты подтверждают ошибки для порога, косметических дублей, запрещённых сопротивлений и превышения health budget. Правило добавлено в CI для трёх ОС. Проверки: fmt, clippy -D warnings, cargo test --workspace (295 тестов), campaign/biome3/biome5 smoke. Коммит 88e7e08.'
created_at: 2026-12-29T19:18:46.985883Z
updated_at: 2026-12-30T12:36:12.617415Z
completed_at: 2026-12-30T12:36:12.617415Z
reopened_at: null
deleted_at: null
---

Автоматически проверять по данным каждого уровня долю эксклюзивных архетипов среди всех присутствующих типов, включая боссов: unique/total >= 0.60; отдельно отклонять чисто косметические псевдоуникальные типы через явные идентификаторы поведения. Проверять ссылки на бюджет силы и допустимые сопротивления. Критерий: CI падает при нарушении порога и выводит отчёт по каждому из пяти уровней.
