---
schema: 1
id: SUB-01MB9SMSHEWYEQJBAWCF8Y2591
kind: subtask
title: Подтвердить CI и кроссплатформенную сборку
priority: 20
parent: TSK-01MB8WZZQ3AHAKEBF5E1DVFX1P
depends_on:
    - SUB-01MB9SMCK4R6RKXB30RGQ2CJZA
created_at: 2027-01-01T23:34:01.0069244Z
updated_at: 2027-01-01T23:34:11.9351491Z
completed_at: null
reopened_at: null
deleted_at: null
---

Третья часть после локальной оптимизации. Оценить optional sccache/rust-cache по baseline; применить CI cache только при обоснованном выигрыше, с MIT-совместимой лицензией и работой без инструмента. Запустить/получить Windows/Linux/macOS CI или явно зафиксировать внешний блокер; не закрывать родителя без требуемых подтверждений. Проверить release и resource-e2e конфигурацию, AGENTS рекомендации. Коммит CI при изменениях.
