---
schema: 1
id: SUB-01MBAAGWFQFK6WRT49AKCWJ6P9
kind: subtask
title: Исправить resource browser, ошибки и длинные пути
priority: 34
parent: TSK-01MB8NWBNPBW8FN5KW7VPTGH2B
result: Resource browser исправлен и принят. Общий truncate_to_width теперь добавляет явный … и оставляет short strings неизменными; Last action/global Error используют draw_wrapped_text и сохраняют полный field path. Добавлены tests для ellipsis/short/wrapped long path. Empty/error/selected PNG обновлены и прочитаны на 1280×720/1920×1080; file row имеет признак продолжения, полный path доступен в detail. Save/Revert/Close и keyboard/gamepad покрыты resource UI tests; --resource-smoke и --scenario-smoke прошли. fmt, clippy -D warnings, полный workspace test --test-threads=1 зелёные. DOC-01MBA2CA3WQMCPEZRM217Z6ZM2 и DOC-01MBA46W89AYT6JKPQPA8NSSNA обновлены. Commit f1dede3.
created_at: 2027-01-02T04:28:58.7437524Z
updated_at: 2027-01-02T04:45:36.1714244Z
completed_at: 2027-01-02T04:45:36.1714244Z
reopened_at: null
deleted_at: null
---

Часть TSK-01MB8NWBNPBW8FN5KW7VPTGH2B по DOC-01MBA2CA3WQMCPEZRM217Z6ZM2. Устранить обрезку Last action error/global Error и file rows: wrapping по доступной ширине, достаточная detail-height, читаемый ellipsis/перенос без потери полного текста в detail. Проверить Save/Revert/Close, invalid documents, empty/error/selected states, keyboard/gamepad и mouse. Обновить --ui-snapshot кадры обоих размеров, добавить regression checks, прогнать resource/headless и workspace проверки, обновить реестр и закоммитить.

<!-- tasking-decompose:fingerprint=6461e2520bcb3d9292c441222056ef30d8c845adac9b4b3af30720b8b2af9430:index=0 -->
