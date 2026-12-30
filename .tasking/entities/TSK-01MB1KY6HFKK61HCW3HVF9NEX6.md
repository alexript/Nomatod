---
schema: 1
id: TSK-01MB1KY6HFKK61HCW3HVF9NEX6
kind: task
title: Реализовать последовательность игровых состояний
priority: 10
parent: STO-01MB1KJWGS2V4FN6RDT4847M2T
depends_on:
    - TSK-01MB1KND7H441HQN6FCDP0BSR9
    - TSK-01MB1KV5DB7PRVRX84KHBZKMN8
result: 'Последовательность игровых состояний завершена. Коммит 2f4ecdb: checked CampaignFlow объединяет запуск, level/operator select, Equipment, Briefing, Playing/Paused, death/retry, Results и CampaignComplete, unlocked progress и BrigadeInventory phase integration. Коммит 8bf7e00: --campaign-flow-smoke подтверждает идентичный полный цикл клавиатуры/геймпада, same-operator retry, смену оператора между попытками и открытие следующего уровня после эвакуации. Смена внутри уровня исключена инвентарём. Все стандартные проверки и 178 тестов прошли.'
created_at: 2026-12-29T19:20:22.3194806Z
updated_at: 2026-12-30T00:26:34.7617226Z
completed_at: 2026-12-30T00:26:25.1671952Z
reopened_at: null
deleted_at: null
---

Связать запуск, выбор уровня и оператора, экипировку бригады, неполный briefing, игру, паузу, смерть/повтор, эвакуацию, результаты и открытие следующего уровня. Зафиксировать выбранного оператора до завершения попытки. Критерий: все переходы доступны клавиатурой/геймпадом, повтор уровня другим оператором возможен, смена внутри уровня исключена.
