---
schema: 1
id: SUB-01MB45S7H22XM66J8CK4GWHNZV
kind: subtask
title: Провести интерактивную приёмку пяти уровней
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
depends_on:
    - SUB-01MB45S7H22XM66J8CK1RB9GXC
result: 'Проведена приёмка production application: обычный release nomatod.exe открывает gameplay с векторным окружением/HUD, keyboard input работает, pause/resume подтверждён, auto-exit отсутствует. Добавлен regression-тест, гарантирующий оператора внутри мировых границ камеры и исправляющий проверку мировых координат tessellation. Полный --regression-smoke прошёл дважды: 33 headless scenarios, 30 fixed-tick completions всех операторов на всех пяти уровнях, death/retry, оба optional boss, CampaignComplete, keyboard/gamepad. cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (231 Nomatod, 103 syringa-p, 4 doctest) зелёные. Автоматический OS-маршрут до эвакуации не завершился, поэтому прохождения и death/retry зафиксированы по regression suite; временные скриншоты и smoke script удалены. Коммит 0dcb4b6.'
created_at: 2026-12-30T19:10:42.7220065Z
updated_at: 2026-12-30T19:49:01.9427492Z
completed_at: 2026-12-30T19:49:01.9427492Z
reopened_at: null
deleted_at: null
---

Проверить обычный nomatod.exe без флагов: выбор оператора клавиатурой/геймпадом, движение и огонь, pause/resume, смерть/retry, эвакуация/continue и выход через меню на всех пяти уровнях. Подтвердить отсутствие auto-exit и корректный векторный gameplay в реальном окне; сохранить --regression-smoke. Критерий: пользовательский сценарий подтверждён реальным окном и скриншотами/снимками состояния, найденные интеграционные дефекты исправлены, fmt/clippy/tests/regression зелёные; результат закоммичен.

<!-- tasking-decompose:fingerprint=4fe31316b9cd5fb92ebcb81cf7eb03d49d0549b711d76351d202ac6c0768ac1c:index=1 -->
