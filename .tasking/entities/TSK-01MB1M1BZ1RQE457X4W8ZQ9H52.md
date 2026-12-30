---
schema: 1
id: TSK-01MB1M1BZ1RQE457X4W8ZQ9H52
kind: task
title: Выполнить сквозную приёмку кампании и обоих способов управления
priority: 20
parent: STO-01MB1KJXH723ACMP124N7Y2MSB
depends_on:
    - TSK-01MB1KY8EASSFEEEH2P0BEEFMT
    - TSK-01MB1M17QC8NQVDA36HB2Z6DC0
    - TSK-01MB1M1920MRKG76HP85ZX7GAG
    - TSK-01MB1M19K8JFMVMJQ9TEGH0PKE
    - TSK-01MB1M1BECD1542Q7ADHV1TBEJ
result: 'Сквозная приёмка завершена. --campaign-acceptance-smoke проходит новый сейв до CampaignComplete с реальной смертью/retry и неизменным оператором попытки, блокировкой смены оператора, пятью уровнями и необязательными боссами. Проверены Echo Coil и Adaptive Core, retry обоих боёв, прямой контакт с боссом уровня 2 и обход уровня 4. Дополнительно validate_campaign_routes подтверждает всех шести операторов на всех уровнях. Клавиатура и геймпад дают идентичный итог: completed/unlocked=5, четыре уникальных основных артефакта, шесть loadouts, 836 fixed ticks; повторное открытие сохранения совпадает. Сценарий добавлен в regression (31 headless scenario). Проверки: fmt, clippy -D warnings, cargo test --workspace (305 тестов), regression. Коммит ce67ece.'
created_at: 2026-12-29T19:22:06.1773872Z
updated_at: 2026-12-30T14:34:43.4508996Z
completed_at: 2026-12-30T14:34:43.4508996Z
reopened_at: null
deleted_at: null
---

Пройти путь от нового сохранения до финальной эвакуации, включая выбор/экипировку, смерть/повтор, артефакты и необязательных боссов. Отдельно проверить кампанию клавиатурой и критический маршрут геймпадом, всех операторов на всех уровнях. Критерий: нет блокеров прохождения, запрет смены оператора соблюдён, сохранение после перезапуска продолжает тот же прогресс.
