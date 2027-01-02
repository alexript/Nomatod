---
schema: 1
id: BUG-01MBAK8JAGRA0RAXA71BTP0QTE
kind: bug
title: Исправить отсутствие музыки и SFX при входе в уровень из кампании
priority: 30
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
created_at: 2027-01-02T07:01:43.3760132Z
updated_at: 2027-01-02T07:01:43.3760132Z
completed_at: null
reopened_at: null
deleted_at: null
---

Пользователь сообщает: главное меню → continue campaign → любой уровень (операция) → любой оператор → «ввод» (start) в calibration room. Уровень запускается, но нет ни музыки, ни звуков эффектов. Esc (пауза) → resume: музыка и эффекты включаются и дальше работают.

Интерпретация: при переходе меню→геймплей аудио остаётся в состоянии паузы/не получает первый gameplay cue, а цикл pause/resume приводит desired state в норму — значит, переход в Playing не применяет корректное аудио-состояние на worker, и его «дотягивает» только явный resume.

Контекст: ApplicationAudio работает через AudioWorker (BUG-01MB8YM215RM3Y64CPXAS3PSAG, коммит 2b735b1: generation-tracked pending cues, immediate desired pause-state, watermark pump на worker); старт потока start_paused с priming до window_ready введён в BUG-01MB8PRRR97E7PJXCBBQNMQD9R (dd8ed0c). Подозрительные места: применение desired pause-state при переходе CampaignFlow меню→Playing, первый pending cue музыки на worker при входе в уровень, SFX trigger, отбрасываемый в paused-состоянии, priming/pause-логика вокруг старта уровня.

Требуется:
1. Воспроизвести точный сценарий: main menu → continue campaign → level → operator → briefing → вход в уровень (calibration room); зафиксировать native метрики worker (desired/applied pause state, produced/consumed, pending cues и их generation), состояние SfxDirector по тикам и момент включения музыки; сравнить состояние до Esc/resume и после.
2. Локализовать корневую причину и устранить: вход в геймплей должен сам запускать музыку и SFX без ручного pause/resume; поведение паузы/сворачивания окна не регрессирует (пауза при потере фокуса, resume, выход в меню).
3. Добавить повторяемую проверку этого перехода (расширить существующий native/headless smoke, например campaign-flow/audio smoke, метриками pause state и фактом звучания музыки/SFX сразу после входа в уровень).

Критерий: подтверждённая корневая причина устранена; музыка и звуки эффектов присутствуют сразу после входа в уровень из кампании на реальном Windows-прогоне; 0 underrun/rebuffer/budget/stream/pump errors; fmt/clippy -D warnings/cargo test --workspace зелёные. Ресурсоёмкие проверки последовательно: CARGO_BUILD_JOBS<=2, --test-threads=1, без параллельных GPU device.
