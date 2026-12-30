---
schema: 1
id: TSK-01MB1KV5QQT3RPM8CS31Q2RA9Y
kind: task
title: Реализовать сохранение прогресса и настроек
priority: 20
parent: STO-01MB1KJW2WFSX1X7N3K2MT030D
depends_on:
    - TSK-01MB1KNDCRXWATRZKKPTBXG7TK
    - TSK-01MB1KRAC7C1Q18NKR7NXJF71P
    - TSK-01MB1KV5DB7PRVRX84KHBZKMN8
result: 'Сохранение прогресса завершено. Коммит be7227f: SaveData schema v1 для прогресса/артефактов/шести loadout/языка/controls, platform data roots Windows/Linux/macOS, validated temp+flush и атомарная замена MoveFileExW/rename, backup и LoadReport recovery diagnostics. Коммит 63fc23f: --save-smoke подтверждает персистентность полного состояния, последний valid backup, поведение при повреждении обеих копий/schema, восстановление и cleanup. Реальные файловые сценарии прошли на Windows; кроссплатформенные пути и Unix/Windows replace реализованы в коде, ручные Linux/macOS проверки не выполнялись. Все стандартные проверки и 201 тест прошли.'
created_at: 2026-12-29T19:18:43.1917584Z
updated_at: 2026-12-30T01:16:23.9366061Z
completed_at: 2026-12-30T01:16:12.4412141Z
reopened_at: null
deleted_at: null
---

Сохранять пройденные/открытые уровни, найденные артефакты, экипировку бригады, язык и назначения управления в платформенном каталоге данных. Добавить версии схемы, атомарную запись и безопасное восстановление после повреждения. Критерий: прогресс переживает перезапуск на трёх ОС, повреждённый файл не стирает последнее валидное состояние и даёт понятное сообщение.
