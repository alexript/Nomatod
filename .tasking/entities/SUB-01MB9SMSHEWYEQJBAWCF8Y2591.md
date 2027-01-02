---
schema: 1
id: SUB-01MB9SMSHEWYEQJBAWCF8Y2591
kind: subtask
title: Подтвердить CI и кроссплатформенную сборку
priority: 20
parent: TSK-01MB8WZZQ3AHAKEBF5E1DVFX1P
depends_on:
    - SUB-01MB9SMCK4R6RKXB30RGQ2CJZA
result: 'Локальная CI/cache оценка завершена, коммит aae0519 документирует политику. .github/workflows/ci.yml уже содержит Swatinem/rust-cache@v2 и debug/release + platform smoke на Windows/Linux/macOS; sccache не добавлен, поскольку дополнительный wrapper не обоснован замерами и сборка без него обязательна. Release workspace прошёл за 7m29s. Resource-e2e сохраняет отдельный --target-dir editor-resource-e2e-cache; общий target не используется. Статус сохранён в target/build-diagnostics/ci.json. Внешний блокер: gh auth status = 401 Bad credentials. Свежий push/dispatch не выполнялся. Публичный последний run 53157369176 на старом SHA c6bf02d: Windows/Ubuntu failure на Run tests, macOS cancelled; это не результат текущего change. Родительская TSK-01MB8WZZQ3AHAKEBF5E1DVFX1P НЕ закрывается до свежего трёхОС CI.'
created_at: 2027-01-01T23:34:01.0069244Z
updated_at: 2027-01-02T01:17:52.9559231Z
completed_at: 2027-01-02T01:17:52.9559231Z
reopened_at: null
deleted_at: null
---

Третья часть после локальной оптимизации. Оценить optional sccache/rust-cache по baseline; применить CI cache только при обоснованном выигрыше, с MIT-совместимой лицензией и работой без инструмента. Запустить/получить Windows/Linux/macOS CI или явно зафиксировать внешний блокер; не закрывать родителя без требуемых подтверждений. Проверить release и resource-e2e конфигурацию, AGENTS рекомендации. Коммит CI при изменениях.
