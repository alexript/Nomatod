---
schema: 1
id: TSK-01MB1KYCXWDGYZ24PZNW5ZCQN9
kind: task
title: Оптимизировать аудиодвижок и нагрузку голосов
priority: 20
parent: STO-01MB1KJWQX4YB0F0VQQE5HGMCJ
depends_on:
    - TSK-01MB1KY9NCHHG38BZS0TSW0NC8
    - TSK-01MB1KYA4D0JZCETCQG5AAKS0V
    - TSK-01MB1KYANK394BC8DGQX1DJC9S
    - TSK-01MB1KYB4P8NC59EZ9RT8V67JK
    - TSK-01MB1KYBWFBTZVYQVYFA9VQ54A
    - TSK-01MB1KYCFPBEE1REM9P893FVNG
related_to:
    - TSK-01MB5QY1KC889EMWFHH5S2HH30
    - TSK-01MB5QZE5YR4P0H7SGSWZAGS97
    - TSK-01MB5R940VBJ8D8MX61MBPKZ24
result: 'Аудиодвижок оптимизирован: FM routing, carriers, master level и phase increments четырёх операторов вычисляются один при создании FmVoice, а не на каждом сэмпле. Существующие fixed-slot voice stealing, приоритеты, cooldowns, bypass и настройки качества сохранены. Добавлен --audio-performance-smoke: 8 голосов + delay/reverb/distortion, 48000 кадров за ~0.47s CPU при 1s аудио (0.47x realtime при бюджете <=2x), 0 аллокаций в callback после warmup, 0 underruns и отсутствие аллокаций при bypass. Feedback-smoke ранее подтвердил неизменность игрового результата при отключении эффектов. Сценарий добавлен в regression (28 headless scenarios). Проверки: fmt, clippy -D warnings, cargo test --workspace (305 тестов), итоговый regression. Коммит 59a35a4.'
created_at: 2026-12-29T19:20:28.8601527Z
updated_at: 2026-12-31T09:53:33.6920476Z
completed_at: 2026-12-30T13:44:51.2824788Z
reopened_at: null
deleted_at: null
---

Добавить voice stealing, приоритеты, кэширование неизменных вычислений, контроль аллокаций в audio callback и настройки качества эффектов. Измерить CPU и задержку на минимальной целевой конфигурации. Критерий: заданный бюджет аудио соблюдается при самом насыщенном encounter, отключение лишних голосов/эффектов не меняет игровую логику.
