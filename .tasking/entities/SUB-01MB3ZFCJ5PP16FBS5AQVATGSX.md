---
schema: 1
id: SUB-01MB3ZFCJ5PP16FBS5AQVATGSX
kind: subtask
title: Подключить результаты и проверить сквозные UI-маршруты
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
depends_on:
    - SUB-01MB3ZFCJ5PP16FBS5AMCSHQFV
result: 'Results интегрированы в production MenuController/NomatodApplication через show_result и отделённый ResultScreen::choose_action; существующий VerticalSliceRoom API сохранён. Добавлен векторный results_visual для Death/Evacuation/CampaignComplete с попыткой, оператором, артефактами и focused actions. Retry, Continue, Return, разблокировка уровней и финальный экран кампании используют реальные CampaignFlow/Inventory переходы. Добавлены сквозные тесты gamepad death → hot-plug → retry/return и main menu → level/operator → briefing → gameplay placeholder → pause/settings/equipment → results для всех пяти уровней с continue и CampaignComplete. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (220 Nomatod, 103 syringa-p, 4 doctest); --menu-smoke; --hud-smoke; --window-smoke. Коммит 2b20b2a.'
created_at: 2026-12-30T17:20:28.741919Z
updated_at: 2026-12-30T17:58:47.2896298Z
completed_at: 2026-12-30T17:58:47.2896298Z
reopened_at: null
deleted_at: null
---

Связать Results с состоянием приложения и векторным UI: результаты смерти и эвакуации, retry, continue, возврат к выбору уровня. Добавить интеграционные тесты полного маршрута main menu → level/operator → briefing → gameplay placeholder → pause/settings/equipment → results с клавиатуры и геймпада, включая hot-plug. Критерий: все экраны задачи доступны в production application без scripted input, выбор сохраняется, fmt/clippy/tests и интерактивный window smoke проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=05175bfb40204ac592c834246628ca719d54baff11353eb61684b0509a7f6eb9:index=2 -->
