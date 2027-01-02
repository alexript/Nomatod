---
schema: 1
id: SUB-01MB9ZTS2Z2491SZF8V3SFCQZP
kind: subtask
title: Автоматизировать все экраны в двух разрешениях
priority: 31
parent: TSK-01MB8NVHF3GAS2Z37TVYFRC600
result: Выполнено коммитом 815036d. --font-acceptance-smoke теперь проходит main/level/operator/equipment/briefing/HUD/pause/F3/settings/death/evacuation/campaign-complete с assertions состояний и Playing перед каждым result. Два размера запускаются отдельными child processes из-за запрета winit EventLoop recreate. Output каталог каждого размера очищается перед capture, поэтому повторный прогон не накапливает PNG. Editor --ui-snapshot сохраняет 10 кадров на размер, добавлены resource empty/error с длинным ID/path. AGENTS обновлён. Результат target/visual-diagnostics/font-screens/{1280x720,1920x1080}/ по 12 game PNG и editor/{...}/ по 10 PNG; manifest.json проверяет количество, logical и actual pixel sizes (Windows scale factor учтён). Всего 44 файла. fmt, workspace clippy -D warnings и test --test-threads=1 зелёные.
created_at: 2027-01-02T01:22:08.6076915Z
updated_at: 2027-01-02T01:59:43.0003975Z
completed_at: 2027-01-02T01:59:43.0003975Z
reopened_at: null
deleted_at: null
---

Первая часть TSK-01MB8NVHF3GAS2Z37TVYFRC600. Расширить font-acceptance smoke или добавить понятный capture так, чтобы одна команда сохраняла все экраны реестра: main/level/operator/equipment/briefing/playing HUD/pause/settings/F3/death/evacuation/campaign complete + 6 editor panels/resource states. Каждый кадр 1280x720 и 1920x1080, стабильные dirs/имена под target/visual-diagnostics/font-screens/. Проверить обязательные states и файлы, команда повторно перезаписывает. AGENTS обновить, fmt/clippy/tests, коммит.
