---
schema: 1
id: SUB-01MB3YCNKJF8962YK4C37B3MZV
kind: subtask
title: Подключить экраны кампании к реальному вводу
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
depends_on:
    - SUB-01MB3YCN7EJ42XWZ08M6HQJ18D
result: 'Задача разделена на последовательные этапы: навигация кампании и pause, настройки и экипировка, результаты и сквозные UI-маршруты.'
created_at: 2026-12-30T17:01:31.1228394Z
updated_at: 2026-12-30T17:20:30.5277192Z
completed_at: 2026-12-30T17:20:30.5277192Z
reopened_at: null
deleted_at: null
---

Связать InputSnapshot с CampaignScreens/Menu/Settings/Results и векторным UI: главное меню, выбор уровня и оператора, briefing, экипировка, pause, результаты и возврат назад. Использовать keyboard/gamepad transitions и существующие правила UI без scripted input; мышь остаётся опциональной. Критерий: все экраны доступны в запущенном приложении с клавиатуры и геймпада, выбор не теряется при hot-plug, добавлены тесты реального маршрута между состояниями; результат закоммичен.
