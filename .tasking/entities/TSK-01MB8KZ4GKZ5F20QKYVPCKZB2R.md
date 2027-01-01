---
schema: 1
id: TSK-01MB8KZ4GKZ5F20QKYVPCKZB2R
kind: task
title: Подтвердить производительность и кроссплатформенную готовность
priority: 2073
parent: STO-01MB8KPVA1KYE0RQHV8KZRBRQ5
depends_on:
    - TSK-01MB8KZ2WKWQM6AHJ6CN5313PH
created_at: 2027-01-01T12:35:34.0354603Z
updated_at: 2027-01-01T12:38:41.0557223Z
completed_at: null
reopened_at: null
deleted_at: null
---

Прогнать финальные игровые и editor smoke на Windows, Linux и macOS через CI и доступные ручные проверки. На согласованной минимальной конфигурации измерить наихудшие штатные сцены при 1080p: цель стабильные 60 FPS, отчёт CPU/GPU frame time, draw calls, triangles, uploads/cache/memory и повторные запуски без роста ресурсов. Завершить команды/документацию редактора и игры, стандартные workspace проверки; результаты сохранить вне git, `.tasking/.lock` и временные файлы не включать в изменения.
