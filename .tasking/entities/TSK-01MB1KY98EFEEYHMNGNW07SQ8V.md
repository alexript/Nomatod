---
schema: 1
id: TSK-01MB1KY98EFEEYHMNGNW07SQ8V
kind: task
title: Подготовить масштабирование контента до 30 уровней
priority: 30
parent: STO-01MB1KJWGS2V4FN6RDT4847M2T
depends_on:
    - TSK-01MB1KY3R9MH09TD9ZY08RF4FD
    - TSK-01MB1KY6HFKK61HCW3HVF9NEX6
    - TSK-01MB1KY6WV7Z83SGH25GDYSNSX
    - TSK-01MB1KY790YV9TEV7ZMS0YKE19
    - TSK-01MB1KY7M9MP6A16GPFZGSMWPQ
    - TSK-01MB1KY830TYBAGBRZ8PKS2WK8
    - TSK-01MB1KY8EASSFEEEH2P0BEEFMT
result: 'Добавлен CampaignManifest с независимой регистрацией карт, путями ResourceSource и параметрическими бюджетами health/attack/artifact quality. Встроены пять текущих уровней; register валидирует уникальность id/path/order и монотонный рост без изменения манифеста при ошибке. --campaign-manifest-smoke регистрирует фиктивные уровни 6–30 без изменения игрового кода, загружает все 30 из ResourcePack, проверяет рост бюджетов, разблокировку/прокрутку UI до level 30 и реальное завершение уровня 30. Unit-тесты подтверждают монотонность и отказ дублирования. Сценарий добавлен в regression (32 headless scenarios). Проверки: fmt, clippy -D warnings, cargo test --workspace (307 тестов), regression. Коммит 649179a.'
created_at: 2026-12-29T19:20:25.1024587Z
updated_at: 2026-12-30T14:49:29.8774268Z
completed_at: 2026-12-30T14:49:29.8774268Z
reopened_at: null
deleted_at: null
---

Добавить манифест кампании, независимую регистрацию карт и параметрические бюджеты роста сложности/качества артефактов; проверить добавление фиктивных уровней сверх пяти без перекомпиляции игрового кода. Критерий: архитектура контента и UI не содержит жёсткого лимита 5 и поддерживает постепенное расширение кампании.
