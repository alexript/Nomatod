---
schema: 1
id: TSK-01MB1M1A5R7T56TPCZX42B3SWR
kind: task
title: Провести визуальный и звуковой аудит всего контента
priority: 30
parent: STO-01MB1KJXA5QV4PXD3A8XYZWHMN
depends_on:
    - TSK-01MB1KY6WV7Z83SGH25GDYSNSX
    - TSK-01MB1KY790YV9TEV7ZMS0YKE19
    - TSK-01MB1KY7M9MP6A16GPFZGSMWPQ
    - TSK-01MB1KY830TYBAGBRZ8PKS2WK8
    - TSK-01MB1KY8EASSFEEEH2P0BEEFMT
    - TSK-01MB1M15WPVR7JNSYRDCS61ZYS
    - TSK-01MB1M18KKFRE76DDHMNHXCQ4J
    - TSK-01MB1M1920MRKG76HP85ZX7GAG
result: 'Аудит завершён и исправлены несоответствия биомов: у всех пяти уровней заданы палитры свода DOC-01MB1TTCTZ8JMP3TX20P23GRKE и по три уникальных векторных мотива. Добавлены content_audit и --content-audit-smoke: проверяются RGBA, контраст текста/danger >= 4.5:1, отсутствие не-JSON ресурсов (17 JSON), валидность и различие 8 FM-партий, ненулевой сигнал, peak <= 1, RMS 0.001..=0.35, DC <= 0.05 и маркеры boss/evacuation. Измеренный RMS 0.020–0.023, peak 0.079–0.096. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (309 passed); cargo run -p nomatod -- --content-audit-smoke; cargo run -p nomatod -- --regression-smoke (33 headless scenarios). Коммит 45d4d61 feat: audit campaign visual and audio design.'
created_at: 2026-12-29T19:22:04.344316Z
updated_at: 2026-12-30T15:01:15.7593654Z
completed_at: 2026-12-30T15:01:15.7593654Z
reopened_at: null
deleted_at: null
---

Проверить шесть операторов, все архетипы врагов, боссов, карты, UI и VFX на соответствие единому своду дизайна; проверить различимость, читаемость телеграфов и баланс FM-микса. Критерий: отсутствуют растровые игровые изображения и записанные музыкальные треки, все элементы следуют своду, найденные несоответствия исправлены.
