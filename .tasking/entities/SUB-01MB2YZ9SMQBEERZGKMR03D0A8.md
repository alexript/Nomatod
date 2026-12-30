---
schema: 1
id: SUB-01MB2YZ9SMQBEERZGKMR03D0A8
kind: subtask
title: Добавить vector UI и menu smoke
priority: 20
parent: TSK-01MB1M17QC8NQVDA36HB2Z6DC0
depends_on:
    - SUB-01MB2YZ9SMQBEERZGKMN62AMPP
    - SUB-01MB2YZ9SMQBEERZGKMQVNTFYR
result: 'MenuController подключён к SettingsMenu: настройки работают из главного меню и паузы, захват привязки не закрывает экран. Добавлены menu_visual с векторными главным меню/паузой/настройками, прокруткой, значениями, binding feedback и keyboard/gamepad подсказками; английская локализация дополнена. --menu-smoke проходит start/continue/campaign/quit, настройку и применение всех параметров, save/reopen, keyboard/gamepad rebind, pause без тиков LevelSession, retry/return, operator lock и смену оператора между попытками; 100 сцен тесселлированы в двух разрешениях. Проверки: cargo run -p nomatod -- --menu-smoke; cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (224 теста). Коммит 50a6328.'
created_at: 2026-12-30T07:52:27.1881891Z
updated_at: 2026-12-30T08:19:20.2080715Z
completed_at: 2026-12-30T08:19:20.2080715Z
reopened_at: null
deleted_at: null
---

Отрисовать главное меню, паузу и настройки векторными панелями/текстом с локализацией и подсказками клавиатуры/геймпада. Добавить --menu-smoke: начало/продолжение, выбор кампании, выход, пауза без тиков симуляции, повтор/возврат, operator lock, применение и сохранение всех настроек, переназначение ввода и тесселляция сцен для клавиатуры и геймпада.

<!-- tasking-decompose:fingerprint=dbebdb2fc3ea6b92193c0778295f411d30060544a83cd35c9538ee877903b546:index=2 -->
