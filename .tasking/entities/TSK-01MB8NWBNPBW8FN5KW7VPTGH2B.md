---
schema: 1
id: TSK-01MB8NWBNPBW8FN5KW7VPTGH2B
kind: task
title: Проверить и подогнать панели редактора музыки и звука
priority: 34
parent: STO-01MB8NTYDSYV6DBX1QMPA7ZSWZ
depends_on:
    - TSK-01MB8NVC4E2MJFCXE10NK5E35E
    - TSK-01MB8NVHF3GAS2Z37TVYFRC600
result: 'История разбита и обе части завершены. Resource browser/errors: wrapping полного field path и явный ellipsis, regression tests и новые PNG (f1dede3). Шесть panels/общие audio graphs: все кадры прочитаны, peak labels и legend overflow исправлены, window smoke расширен до 36 кадров/6 панелей (b7d29c6; предыдущий общий layout 62ea086). Все baseline-отклонения закрыты, реестр DOC-01MBA46W89AYT6JKPQPA8NSSNA обновлён статусами «проверено». Требуемые ui-snapshot/window/resource/scenario smoke, fmt, clippy -D warnings и полный workspace tests зелёные.'
created_at: 2027-01-01T13:09:00.2144497Z
updated_at: 2027-01-02T05:17:18.0604956Z
completed_at: 2027-01-02T05:16:58.5288078Z
reopened_at: null
deleted_at: null
---

Правочная задача истории 04. Проверить и подогнать панели редактора музыки и звука и движковые диагностические экраны под фирменный шрифт.

Требования:
1. Проверить по базовым снимкам (--ui-snapshot по всем вкладкам) и в реальном окне шесть панелей EditorPanel::ALL (Overview, FM Patch, Sequencer, FX & Mixer, SFX & Voices, API Checklist), resource browser, строки Save/Revert/Close и статусы/last_resource_errors в crates/syringa-audio-editor/src (main.rs, patch_lab.rs, score_view.rs, sfx_lab.rs, mixer_fx.rs, capabilities.rs, visualization.rs, resource_store.rs).
2. Плотные таблицы секвенсора/списков и подписи движковых графиков audio viz (оси, легенды, значения спектрограмм/осциллограмм) — проверить читаемость при 18 px и то, что подписи не перекрывают данные; подогнать правками layout-констант без изменения семантики панелей.
3. Проверка: --ui-snapshot и --window-smoke зелёные, headless acceptance зелёный; полная навигация с клавиатуры и геймпада сохранена (мышь опциональна); снимки обновлены; реестр истории 01 обновлён (статус «проверено»).

Критерии готовности:
- Панели проходят чек-лист истории 01; стандартные проверки workspace зелёные.
