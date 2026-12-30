---
schema: 1
id: SUB-01MB3YCPPH8A2CDJWQZB2K3G5V
kind: subtask
title: Провести сквозную приёмку обычного запуска
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
depends_on:
    - SUB-01MB480ZXZG7VJA3W0NM3T2XXV
result: 'Финальная приёмка обычного запуска завершена. Release nomatod.exe без флагов открывает production application; меню/настройки/игровой ввод и pause/resume работают, автоматического выхода нет. В изолированном APPDATA громкость изменена и сохранена при выходе, после перезапуска восстановлена (80%), выход через меню завершился кодом 0. Полный --regression-smoke прошёл: 33 headless scenarios, 30 fixed-tick completions всех операторов на пяти уровнях, death/retry, optional bosses и CampaignComplete. cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (233 Nomatod, 103 syringa-p, 4 doctest) зелёные. Временные скриншоты, smoke scripts и test save roots удалены. Реализация уже зафиксирована коммитами c4578d9 и b8913ab; приёмка не потребовала дополнительных изменений.'
created_at: 2026-12-30T17:01:32.2410205Z
updated_at: 2026-12-30T20:35:12.8522321Z
completed_at: 2026-12-30T20:35:12.8522321Z
reopened_at: null
deleted_at: null
---

Добавить interactive acceptance без scripted gameplay: запуск nomatod.exe без флагов, меню и выбор оператора клавиатурой/геймпадом, старт уровня, движение и огонь, pause/resume, смерть/retry, эвакуация/continue, сохранение и выход через меню. Проверить все пять уровней в production application и отсутствие автоматического завершения; сохранить --regression-smoke для headless проверок. Критерий: пользовательский сценарий эпика подтверждён в реальном окне, fmt/clippy/tests/regression зелёные, найденные интеграционные дефекты исправлены; результат закоммичен.
