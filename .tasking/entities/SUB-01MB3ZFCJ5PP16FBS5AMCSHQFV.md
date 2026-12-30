---
schema: 1
id: SUB-01MB3ZFCJ5PP16FBS5AMCSHQFV
kind: subtask
title: Подключить настройки и экипировку к приложению
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
depends_on:
    - SUB-01MB3ZFCJ5PP16FBS5AK2XGDAV
result: 'SettingsMenu синхронизирован с живыми GameSettings приложения: настройки и keyboard/gamepad rebinding применяются к последующему вводу. ArsenalScreen интегрирован в MenuController и векторный UI: открытие K/North из OperatorSelect, отдельный пункт Equipment в Pause, возврат в исходный экран, подсказки локализованы. Между уровнями доступна экипировка бригады; во время попытки сохраняется InLevel и действуют ограничения active-only. Добавлены тесты live preferences/rebinding, gamepad hot-plug в арсенале, смены снаряжения активного оператора из pause. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (217 Nomatod, 103 syringa-p, 4 doctest); --menu-smoke; --campaign-screens-smoke; --arsenal-smoke; --window-smoke. Реальный Windows маршрут Enter→Enter→K открыл Brigade arsenal, окно закрылось кодом 0; временный снимок удалён. Коммит c56f537.'
created_at: 2026-12-30T17:20:28.741919Z
updated_at: 2026-12-30T17:46:37.1673481Z
completed_at: 2026-12-30T17:46:37.1673481Z
reopened_at: null
deleted_at: null
---

Интегрировать SettingsMenu и Arsenal с реальным InputSnapshot и векторным UI поверх навигации кампании. Поддержать изменение настроек, rebinding, экипировку активного и остальных операторов по существующим правилам InventoryPhase, keyboard/gamepad и возврат назад без потери выбора при hot-plug. Критерий: настройки и экипировка доступны в запущенном приложении, права смены снаряжения соблюдаются, добавлены тесты маршрутов и правил, стандартные проверки проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=05175bfb40204ac592c834246628ca719d54baff11353eb61684b0509a7f6eb9:index=1 -->
