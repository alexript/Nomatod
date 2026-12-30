---
schema: 1
id: TSK-01MB1M1CMBNNBNRK84T4RVG75M
kind: task
title: Проверить запуск и графику на Windows, Linux и macOS
priority: 20
parent: STO-01MB1KJXH723ACMP124N7Y2MSB
depends_on:
    - TSK-01MB1KYCXWDGYZ24PZNW5ZCQN9
    - TSK-01MB1M18KKFRE76DDHMNHXCQ4J
    - TSK-01MB1M1AV9W1FC47803GDS24HN
    - TSK-01MB1M1BECD1542Q7ADHV1TBEJ
result: 'Частичный результат: Windows release и smoke window/vector/audio/input/save/level1 пройдены. CI workflow дополнен release build, native Windows/macOS smoke и Linux Xvfb/PulseAudio smoke. Коммит 95c7427. Для фактической проверки Linux/macOS нужен запуск CI; GitHub API возвращает 401 Bad credentials, токен keyring недействителен. Задача не закрыта до получения результатов этих ОС.'
created_at: 2026-12-29T19:22:06.8597648Z
updated_at: 2026-12-30T14:19:42.2933213Z
completed_at: null
reopened_at: null
deleted_at: null
---

Выполнить ручной smoke-test на каждой ОС и доступных wgpu backend: окно/resize/focus, векторный рендеринг, аудио, клавиатура/геймпад, сохранение и хотя бы один полный уровень. Критерий: известные платформенные различия устранены или явно зафиксированы как блокеры выпуска, CI и release-сборки зелёные.
