---
schema: 1
id: SUB-01MB2YZ9SMQBEERZGKMQVNTFYR
kind: subtask
title: Добавить применение и сохранение настроек
priority: 20
parent: TSK-01MB1M17QC8NQVDA36HB2Z6DC0
result: 'Добавлены Preferences/GameSettings/SettingsMenu. SaveData получил serde(default) preferences с громкостью музыки/SFX, качеством и интенсивностью эффектов и тряской; язык и ControlSettings используют существующие поля, старые saves совместимы. Параметры применяются к StereoMixer/AudioOutput, Scene/ScreenEffects, ParticleSystem, GameCamera и Localizer. Реализованы сохранение/загрузка через SaveStore, валидация диапазонов и controls, регулировка настроек и захват keyboard/gamepad привязок с отклонением конфликтов. Добавлены 3 unit-теста реального применения, round-trip и меню. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (224 теста); cargo run -p nomatod -- --save-smoke. Коммит 2458987.'
created_at: 2026-12-30T07:52:27.1881891Z
updated_at: 2026-12-30T08:09:54.7052796Z
completed_at: 2026-12-30T08:09:54.7052796Z
reopened_at: null
deleted_at: null
---

Реализовать модель настроек громкости музыки/SFX, качества и интенсивности эффектов, тряски, языка и переназначения ввода на существующих ControlSettings, Localizer, графических и аудио API. Применять параметры к реальным runtime-компонентам, сохранять и восстанавливать через существующий save-механизм, проверять конфликты привязок и ограничения значений unit-тестами.

<!-- tasking-decompose:fingerprint=dbebdb2fc3ea6b92193c0778295f411d30060544a83cd35c9538ee877903b546:index=1 -->
