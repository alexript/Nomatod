---
schema: 1
id: SUB-01MBA7YCVHSBBT5SSH7W16Q6K3
kind: subtask
title: Подогнать HUD, обучение и экраны результатов
priority: 33
parent: TSK-01MB8NW7FVPB96SBTK2VTWHC3N
result: HUD, tutorial и death/evacuation/campaign-complete проверены по реальным PNG 1280×720/1920×1080. Energy value вынесено со шкалы; мелкие HUD роли подняты до 0.20 units. Result detail/operator zones и высота action panels скорректированы для переносов. HUD smoke использует удлинённую русской локализацию и проверяет tutorial/artifact/result width и line limits, реальные movement/fire, notices, boss, keyboard/gamepad retry/continue. Зелёные --hud-smoke, --ui-smoke, --game-smoke, --font-acceptance-smoke, fmt, clippy -D warnings и полный workspace test --test-threads=1. Реестр DOC-01MBA46W89AYT6JKPQPA8NSSNA обновлён. Commit 8bb107f. Родитель остаётся открыт до F3/F4 подзадачи.
created_at: 2027-01-02T03:43:55.7613384Z
updated_at: 2027-01-02T04:02:59.351444Z
completed_at: 2027-01-02T04:02:59.351444Z
reopened_at: null
deleted_at: null
---

Часть TSK-01MB8NW7FVPB96SBTK2VTWHC3N. Проверить реальные кадры hud_visual.rs/results_visual.rs на 1280×720 и 1920×1080: HP/energy и tabular digits, meters, tutorial/quotes/prompts, death/evacuation/campaign-complete, retry/continue и operator/artifact rows. Минимальная основная роль 18 px, заголовки 40–56 px, без clipping/overlap и с запасом под удлинённую локализацию. Прогнать --hud-smoke, --ui-smoke, --game-smoke и полный font acceptance; обновить DOC-01MBA46W89AYT6JKPQPA8NSSNA и стандартные workspace проверки. Зафиксировать коммит.

<!-- tasking-decompose:fingerprint=50c97a3be1729e393e067076c814ef281a931a5e4096dfdb790f720a90e4f954:index=0 -->
