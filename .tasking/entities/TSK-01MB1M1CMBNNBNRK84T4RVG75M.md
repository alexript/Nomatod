---
schema: 1
id: TSK-01MB1M1CMBNNBNRK84T4RVG75M
kind: task
title: Проверить запуск и графику на Windows, Linux и macOS
priority: 4020
parent: STO-01MB1KJXH723ACMP124N7Y2MSB
depends_on:
    - TSK-01MB1KYCXWDGYZ24PZNW5ZCQN9
    - TSK-01MB1M18KKFRE76DDHMNHXCQ4J
    - TSK-01MB1M1AV9W1FC47803GDS24HN
    - TSK-01MB1M1BECD1542Q7ADHV1TBEJ
result: 'Частичный результат: Windows release и smoke window/vector/audio/input/save/level1 пройдены. Production application реализован и принят: все пять уровней, шесть операторов, keyboard/gamepad, UI, results, FM audio и saves. Полный --regression-smoke проходит 33 сценария; cargo fmt/clippy/tests зелёные (233 Nomatod, 103 syringa-p, 4 doctest). Обычный release запуск подтверждён, настройки сохраняются и восстанавливаются после перезапуска. CI workflow дополнен release build, native Windows/macOS smoke и Linux Xvfb/PulseAudio smoke (коммит 95c7427). Для фактической проверки Linux/macOS нужен запуск CI: gh auth возвращает 401 Bad credentials, публичный API actions/runs показывает 0 запусков. Локальный WSL Debian не содержит Rust и не монтирует проект Windows, macOS среда отсутствует. Задача не закрыта до получения результатов этих ОС.'
created_at: 2026-12-29T19:22:06.8597648Z
updated_at: 2027-01-01T15:22:47.6453357Z
completed_at: null
reopened_at: null
deleted_at: null
---

Выполнить ручной smoke-test на каждой ОС и доступных wgpu backend: окно/resize/focus, векторный рендеринг, аудио, клавиатура/геймпад, сохранение и хотя бы один полный уровень. Критерий: известные платформенные различия устранены или явно зафиксированы как блокеры выпуска, CI и release-сборки зелёные.
