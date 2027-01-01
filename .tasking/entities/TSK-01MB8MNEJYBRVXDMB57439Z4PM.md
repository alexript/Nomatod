---
schema: 1
id: TSK-01MB8MNEJYBRVXDMB57439Z4PM
kind: task
title: Создать embedded-реестр ресурсов уровней и мигратор старых JSON
priority: 2103
parent: STO-01MB8MKWYJKESXGJYSD4TJMQ12
depends_on:
    - TSK-01MB8KSZBWBHRXTP42ZTECRWVQ
    - TSK-01MB8MNC9TGYV0SHTTH7VDHE8S
created_at: 2027-01-01T12:47:45.2464297Z
updated_at: 2027-01-01T12:49:39.3035491Z
completed_at: null
reopened_at: null
deleted_at: null
---

Реализовать загрузку LevelResource v2 из внешних файлов для редактора и compile-time embedding через `include_str!`/`OnceLock` для production, со строгой проверкой manifest и runtime чтением только из памяти. Добавить явный мигратор `vertical_slice.json`/`biomeN_level.json` в новый формат без скрытых level-specific defaults. Готово e2e: пересобранная игра запускается из пустого cwd после перемещения внешнего `content`, все ссылки валидны, редакторский и embedded парсинг дают одинаковую модель.
