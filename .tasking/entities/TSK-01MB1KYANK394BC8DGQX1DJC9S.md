---
schema: 1
id: TSK-01MB1KYANK394BC8DGQX1DJC9S
kind: task
title: Реализовать секвенсор и формат музыкальных инструкций
priority: 10
parent: STO-01MB1KJWQX4YB0F0VQQE5HGMCJ
depends_on:
    - TSK-01MB1KYA4D0JZCETCQG5AAKS0V
related_to:
    - TSK-01MB5QZD6F39E2YQS9WTZEY4PA
result: 'Секвенсор и музыкальный формат реализованы двумя подзадачами. Коммиты: ea72aba (Score/Track/Note/instructions и валидация) и 352b923 (integer sample timing, loops, double-buffered score switch, compiled Relay/Tundra и smoke). Партии хранятся как Rust-инструкции без внешних треков. Запуск, два loop и переход 120→140 BPM выполнены на точных sample boundaries без накопления drift; некорректные инструкции выдают пути ошибок. Все 94 unit-теста и стандартные проверки прошли.'
created_at: 2026-12-29T19:20:26.5472785Z
updated_at: 2026-12-31T09:48:56.441254Z
completed_at: 2026-12-29T22:27:00.3285045Z
reopened_at: null
deleted_at: null
---

Добавить дорожки, ноты, темп, длительности, программы тембров, циклы и переходы с точным аудиотаймингом. Музыкальные партии хранить как скомпилированные Rust-инструкции/данные генератора в исходниках, без внешних записанных треков. Критерий: трек запускается, зацикливается и сменяется без рассинхронизации; исходные инструкции валидируются.
