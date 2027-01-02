---
schema: 1
id: TSK-01MB8NW7FVPB96SBTK2VTWHC3N
kind: task
title: Проверить и подогнать HUD, обучение и экраны результатов
priority: 33
parent: STO-01MB8NTPWQ1BXFPJS5JT7W0QA1
depends_on:
    - TSK-01MB8NVC4E2MJFCXE10NK5E35E
    - TSK-01MB8NVHF3GAS2Z37TVYFRC600
result: 'Задача разбита и обе части завершены. HUD/results: увеличены мелкие роли, energy value вынесено со шкалы, results/layout и длинная локализация проверены (8bb107f). F3/F4: устранены effects titles/bar labels overlap, spectrum 10/20kHz collision и unsafe numeric insets в общем syringa-p draw path, добавлен regression test (62ea086). Обновлены реальные снимки обоих размеров, реестр DOC-01MBA46W89AYT6JKPQPA8NSSNA и отклонения DOC-01MBA2CA3WQMCPEZRM217Z6ZM2. Все требуемые hud/ui/game/font smoke, fmt, clippy -D warnings и workspace tests зелёные.'
created_at: 2027-01-01T13:08:55.931422Z
updated_at: 2027-01-02T04:28:28.3894025Z
completed_at: 2027-01-02T04:28:14.8743038Z
reopened_at: null
deleted_at: null
---

Вторая правочная задача истории 03 (игровые экраны). Проверить и подогнать HUD, обучение и экраны результатов под фирменный шрифт.

Требования:
1. HUD crates/nomatod/src/hud.rs, hud_visual.rs: HP/энергия/счётчики с табличными цифрами (одинаковая ширина разрядов — фирменное свойство шрифта), выравнивание метров и подписей, prompts клавиш, читаемость поверх игрового кадра, safe area; обучение-подсказки не перекрывают геймплей и не обрезаются.
2. Экраны результатов crates/nomatod/src/results.rs, results_visual.rs: итоговые таблицы, заголовки 40–56 px, подписи операторов, состояния эвакуации/поражения/повтора попытки; выравнивание числовых колонок.
3. Оверлеи F3/F4 (audio debug overlay, diagnostics) остаются читаемыми поверх HUD при новом шрифте: подписи графиков, легенды, значения метрик.
4. Проверка: hud_smoke/ui_smoke/game_smoke зелёные; полная навигация с клавиатуры и геймпада; снимки обновлены; реестр обновлён (статус «проверено»).

Критерии готовности:
- Экраны проходят чек-лист истории 01; стандартные проверки workspace зелёные.
