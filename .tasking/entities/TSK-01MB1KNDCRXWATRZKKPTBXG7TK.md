---
schema: 1
id: TSK-01MB1KNDCRXWATRZKKPTBXG7TK
kind: task
title: Реализовать загрузку и валидацию ресурсов
priority: 20
parent: STO-01MB1KJVAZ0WN1Y7VE2JDYVYDS
depends_on:
    - TSK-01MB1KNC7HJCG50N1338P307W8
    - TSK-01MB1KNCHK3SCWG50R1XNNSJGF
result: 'Добавлены content::ResourceSource, DirectorySource, ResourcePack, ResourceRegistry и ResourceError/ReadError/Kind. Registry валидирует полный ContentBundle при from_source, строит индексы и предоставляет typed operator/weapon/artifact/enemy/level/music/localized с Missing(kind,id). Logical paths запрещают absolute/traversal/backslash/drive и растровые png/jpg/bmp/gif/tga/webp. Pack поддерживает entries и recursive directory; directory backend читает те же JSON. Добавлены 4 unit-теста: typed IDs/localization/missing, directory+pack parity на полном валидном bundle, JSON и semantic paths с enemy.missing, traversal/raster rejection. Временные файлы удалены. Пройдены fmt, Clippy -D warnings и cargo test --workspace (98 passed).'
created_at: 2026-12-29T19:15:34.424308Z
updated_at: 2026-12-29T22:32:59.5302595Z
completed_at: 2026-12-29T22:32:59.5302595Z
reopened_at: null
deleted_at: null
---

Добавить реестр ресурсов, чтение данных из пакета/файлов, диагностику отсутствующих идентификаторов и валидацию контентных ссылок. Не вводить поддержку растровых спрайтов. Критерий: корректные данные загружаются на всех ОС, а повреждённый контент даёт конкретную ошибку с путём и идентификатором.
