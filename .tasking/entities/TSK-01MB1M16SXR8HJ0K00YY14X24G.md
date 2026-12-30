---
schema: 1
id: TSK-01MB1M16SXR8HJ0K00YY14X24G
kind: task
title: Создать экраны выбора уровня, оператора и briefing
priority: 20
parent: STO-01MB1KJX2B12WNBJ4C5HTMXY6J
depends_on:
    - TSK-01MB1KRC2NEPSTKS07MK03HCYG
    - TSK-01MB1KV5DB7PRVRX84KHBZKMN8
    - TSK-01MB1KY6HFKK61HCW3HVF9NEX6
    - TSK-01MB1M16B70D2P3W7YH2M81D9W
result: 'Экраны LevelSelect, OperatorSelect и Briefing реализованы коммитами `d819805` и `9594df1`. Модель связывает CampaignFlow, MenuList, реальные Level/Operator/BrigadeInventory; поддерживает 32+ уровня, повтор пройденных, шесть карточек с профилями и loadout, двухэтапное подтверждение и типизированный redacted briefing без geometry/spawns. Векторный renderer строит списки, сетку 3×2 и unknown-разрывы. `--campaign-screens-smoke` подтверждает одинаковый keyboard/gamepad сценарий, 32-level scroll, replay и 72 тесселлированные сцены при двух разрешениях. Все критерии выполнены: fmt, Clippy `-D warnings`, 216 тестов.'
created_at: 2026-12-29T19:22:00.8939237Z
updated_at: 2026-12-30T02:25:45.5348576Z
completed_at: 2026-12-30T02:25:35.3716028Z
reopened_at: null
deleted_at: null
---

Добавить список открытых уровней и шесть карточек операторов с характером, параметрами, специализацией и текущей экипировкой. Briefing нового уровня даёт лишь частичную развединформацию и не раскрывает полный состав/карту. Критерий: выбор подтверждается до старта, повтор пройденного уровня доступен, все возрасты/описания соответствуют профилям, UI масштабируется на 30+ уровней.
