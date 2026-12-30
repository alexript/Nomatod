---
schema: 1
id: SUB-01MB3ZFCJ5PP16FBS5AK2XGDAV
kind: subtask
title: Подключить навигацию кампании к реальному вводу
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
created_at: 2026-12-30T17:20:28.741919Z
updated_at: 2026-12-30T17:20:28.741919Z
completed_at: null
reopened_at: null
deleted_at: null
---

Связать InputSnapshot и MenuController/CampaignScreens в NomatodApplication: главное меню, выбор уровня и оператора, briefing, pause/resume, возврат назад и выход через меню. Использовать существующие ControlSettings и keyboard/gamepad transitions без scripted input в production; мышь остаётся опциональной. Сохранять выбор при gamepad hot-plug. Критерий: маршруты доступны в запущенном приложении с клавиатуры и геймпада, добавлены тесты реальных переходов между состояниями, fmt/clippy/tests и window smoke проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=05175bfb40204ac592c834246628ca719d54baff11353eb61684b0509a7f6eb9:index=0 -->
