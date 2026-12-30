---
schema: 1
id: SUB-01MB45S7H22XM66J8CK1RB9GXC
kind: subtask
title: Добавить production vector gameplay renderer
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
result: 'Добавлен production GameplayRenderer для всех пяти уровней: data-driven vector environment, CharacterAnimation выбранного оператора, common/biome enemies и bosses, camera следования за игроком и HudPresenter с экранными координатами. Renderer подключён к GameplaySession и NomatodApplication::render вместо placeholder; последний InputSnapshot используется только для HUD prompts. Добавлена тесселяция всех уровней на 1280×720 и 900×600 с проверкой непустых конечных meshes и неизменности runtime.tick. Обычный nomatod.exe показал реальный gameplay-кадр с HUD/окружением, временный снимок удалён. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (230 Nomatod, 103 syringa-p, 4 doctest); --vector-smoke; --window-smoke. Коммит fa3b58d.'
created_at: 2026-12-30T19:10:42.7220065Z
updated_at: 2026-12-30T19:25:12.6258266Z
completed_at: 2026-12-30T19:25:12.6258266Z
reopened_at: null
deleted_at: null
---

Создать общий renderer GameplaySession с существующими векторными environment, operator rigs, enemies/bosses, VFX, camera и HUD для всех пяти уровней. Подключить его к NomatodApplication::render вместо gameplay placeholder, без изменения fixed-tick состояния и без растровых ресурсов. Критерий: все пять уровней создают непустые конечные vector meshes на двух разрешениях, игрок/враги/HUD присутствуют, render не меняет игровой результат, fmt/clippy/tests и vector smokes проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=4fe31316b9cd5fb92ebcb81cf7eb03d49d0549b711d76351d202ac6c0768ac1c:index=0 -->
