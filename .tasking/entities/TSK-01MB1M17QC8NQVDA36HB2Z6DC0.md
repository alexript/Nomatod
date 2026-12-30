---
schema: 1
id: TSK-01MB1M17QC8NQVDA36HB2Z6DC0
kind: task
title: Создать главное меню, паузу и настройки
priority: 20
parent: STO-01MB1KJX2B12WNBJ4C5HTMXY6J
depends_on:
    - TSK-01MB1KNEKC7RXR3WJPF623NC62
    - TSK-01MB1KV5QQT3RPM8CS31Q2RA9Y
    - TSK-01MB1KY6HFKK61HCW3HVF9NEX6
    - TSK-01MB1KY9NCHHG38BZS0TSW0NC8
    - TSK-01MB1M16B70D2P3W7YH2M81D9W
result: 'Главное меню, пауза и настройки реализованы через три подзадачи. MenuController покрывает start/continue/campaign/quit, pause/resume/retry/return и operator lock; GameSettings/SettingsMenu применяют и сохраняют громкость музыки/SFX, качество/интенсивность эффектов, тряску, язык и keyboard/gamepad привязки; menu_visual отрисовывает векторные экраны. Сквозной --menu-smoke проверил полный сценарий и 100 тесселлированных сцен, --campaign-flow-smoke и --save-smoke также пройдены. Стандартные fmt/clippy и 224 workspace-теста зелёные. Коммиты: 87b9814 (модель меню), 2458987 (настройки), 50a6328 (vector UI и smoke).'
created_at: 2026-12-29T19:22:01.8363385Z
updated_at: 2026-12-30T08:19:34.6844345Z
completed_at: 2026-12-30T08:19:20.2080715Z
reopened_at: null
deleted_at: null
---

Добавить начало/продолжение, выбор кампании, выход, паузу/повтор/возврат, громкость музыки и SFX, качество/интенсивность эффектов, тряску, язык и переназначение ввода. Критерий: настройки применяются и сохраняются, пауза останавливает симуляцию, меню не позволяет обойти запрет смены оператора на уровне.
