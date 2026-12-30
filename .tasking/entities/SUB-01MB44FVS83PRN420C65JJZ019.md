---
schema: 1
id: SUB-01MB44FVS83PRN420C65JJZ019
kind: subtask
title: Подключить смену оружия и улучшений к вводу
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
result: 'WeaponNext/WeaponPrevious подключены к VerticalSliceInput и общей CampaignRoom для всех уровней через L/I и shoulder-кнопки. Добавлены BrigadeInventory::switch_weapon_previous и фильтр доступного оружия по ArtifactRegistry совместимости: несовместимые предметы пропускаются, циклы next/previous сохраняют active operator и существующие energy/loadout правила. Выбор оружия создаёт VerticalSliceEvent::WeaponChanged и используется GameFeedback. Тест подтверждает клавиатурное и gamepad переключение, изменение полного DamagePacket реальных ActiveShot и возврат к исходному оружию. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (228 Nomatod, 103 syringa-p, 4 doctest); --vertical-slice-smoke; --campaign-routes-smoke; --window-smoke. Коммит 4e7e0cd.'
created_at: 2026-12-30T18:48:07.2087407Z
updated_at: 2026-12-30T18:57:58.2666321Z
completed_at: 2026-12-30T18:57:58.2666321Z
reopened_at: null
deleted_at: null
---

Добавить WeaponNext/WeaponPrevious и применение улучшений в общую GameplaySession через InputSnapshot для всех уровней. Использовать BrigadeInventory/ArtifactRegistry и реальные projectile/characteristics без параллельных правил, сохранять active operator и energy fraction. Критерий: клавиатура и геймпад меняют оружие циклически в обе стороны, выстрелы и характеристики соответствуют выбранному артефакту, несовместимые предметы отклоняются, fixed-tick тесты и стандартные проверки проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=210b21fa0a0bd38b028746956073c8b300caa89c5c4f00f08a5738231b6b2e3f:index=0 -->
