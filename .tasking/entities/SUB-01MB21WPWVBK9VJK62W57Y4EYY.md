---
schema: 1
id: SUB-01MB21WPWVBK9VJK62W57Y4EYY
kind: subtask
title: Добавить интеграционный effects smoke
priority: 20
parent: TSK-01MB1KNEKC7RXR3WJPF623NC62
depends_on:
    - SUB-01MB21WPWVBK9VJK62W291MC98
result: Добавлен реальный --effects-smoke, коммит 2637c31. Единый wgpu-сценарий создаёт Shot/Explosion/Hit и continuous Ambient, меняет intensity/reduced_motion/light direction во время работы, заполняет world/UI до точных лимитов 512/128 с dropped observations, проверяет finite mesh и динамические тени движущегося тела. Full filters → reduced filters → bypass → filters выполняются в runtime; Telegraph emits все 16 частиц и рендерится при intensity=0 и reduced glow. Resize подтверждён событием, 90+ кадров после него представлены; общий frame cap предотвращает зависание. Smoke успешно завершён, cargo fmt/clippy -D warnings/test workspace прошли (156 тестов).
created_at: 2026-12-29T23:24:13.5956681Z
updated_at: 2026-12-29T23:44:27.3344826Z
completed_at: 2026-12-29T23:44:27.3344826Z
reopened_at: null
deleted_at: null
---

Создать реальный --effects-smoke с частицами выстрелов/взрывов/попаданий/окружения, фильтрами, тенями, изменением параметров и intensity в runtime. Проверить пределы нагрузки, сохранение telegraphs при reduced effects, корректный resize и конечный векторный/GPU вывод.

<!-- tasking-decompose:fingerprint=33f0c8455916155d15dd5655c5fc2ce39f7fdaa786879b1171f022698aa4d67b:index=2 -->
