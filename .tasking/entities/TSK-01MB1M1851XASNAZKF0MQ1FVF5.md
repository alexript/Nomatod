---
schema: 1
id: TSK-01MB1M1851XASNAZKF0MQ1FVF5
kind: task
title: Создать HUD, обучение и экраны результатов
priority: 20
parent: STO-01MB1KJX2B12WNBJ4C5HTMXY6J
depends_on:
    - TSK-01MB1KRB73ZAP6J2TM02QEB79P
    - TSK-01MB1KV5DB7PRVRX84KHBZKMN8
    - TSK-01MB1KV6C9P48JWCBHPP4131X1
    - TSK-01MB1KY6HFKK61HCW3HVF9NEX6
    - TSK-01MB1M16B70D2P3W7YH2M81D9W
result: 'HUD, обучение и экраны результатов реализованы через три подзадачи. HudPresenter читает реальные HP/ресурс/оружие, события артефакта/чекпоинта, босса, подсказки и реплики; обучение keyboard/gamepad не меняет fixed-tick результат. ResultModel/ResultScreen используют фактические предметы и причину смерти, поддерживают retry/continue и operator lock. hud_visual добавляет векторные индикаторы и экраны. --hud-smoke, --vertical-slice-smoke и --campaign-flow-smoke пройдены; fmt/clippy и 230 workspace-тестов зелёные. Коммиты: 63aa205, f07dc96, 2e5c866.'
created_at: 2026-12-29T19:22:02.2734325Z
updated_at: 2026-12-30T08:41:48.4137268Z
completed_at: 2026-12-30T08:41:38.5637626Z
reopened_at: null
deleted_at: null
---

Отображать HP, ресурс и выбранное оружие, получение артефакта, чекпоинт, здоровье активного босса, контекстные подсказки и реплики оператора. Добавить экраны смерти, эвакуации и финала с найденными предметами и повтором/продолжением. Критерий: информация читается в бою, обучение не блокирует управление, результаты соответствуют фактическому состоянию попытки.
