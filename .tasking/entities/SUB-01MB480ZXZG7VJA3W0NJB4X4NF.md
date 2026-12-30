---
schema: 1
id: SUB-01MB480ZXZG7VJA3W0NJB4X4NF
kind: subtask
title: Подключить сохранение прогресса и настроек
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
result: 'SaveStore/GameSettings подключены к production NomatodApplication: загрузка при старте, предупреждение о recovery, атомарные save_now после результатов, SettingsClosed/EquipmentClosed, Quit и CloseRequested. SaveData обратносовместимо дополнен active_operator; CampaignFlow::restore_progress восстанавливает completed/unlocked levels и выбранного оператора, BrigadeInventory::restore_loadouts проверяет ссылки и восстанавливает арсенал/loadouts. Добавлен изолированный тест нового экземпляра: Rin, 2 unlocked levels, 6 loadouts и music volume сохраняются; повреждённый primary восстанавливается из последнего валидного backup. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (232 Nomatod, 103 syringa-p, 4 doctest); --save-smoke; --window-smoke. Коммит c4578d9.'
created_at: 2026-12-30T19:49:54.2392819Z
updated_at: 2026-12-30T20:04:12.6318768Z
completed_at: 2026-12-30T20:04:12.6318768Z
reopened_at: null
deleted_at: null
---

Подключить SaveStore/GameSettings к production NomatodApplication: загрузка при старте с обработкой повреждённых файлов, атомарное сохранение прогресса кампании, разблокировки уровней, арсенала/loadouts, выбранного оператора и настроек. Синхронизировать изменения после результатов, экипировки и SettingsMenu. Критерий: перезапуск восстанавливает прогресс и настройки, повреждённый primary восстанавливается из backup без потери приложения, save smoke и стандартные проверки проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=9166e705e1f7e51cf1da2e009eaa0cc4ca61e22bacdb3b109f5f8257c8837897:index=0 -->
