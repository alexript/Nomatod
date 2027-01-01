---
schema: 1
id: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
kind: task
title: Устранить причины underrun и заиканий в аудиодвижке и интеграции
priority: 40
parent: STO-01MB5QWM47BA6SZ167578QKY1S
depends_on:
    - TSK-01MB5QXYK89ZSH28VK0K1CJQBB
    - TSK-01MB5QXZEYRXQ1WHT5YPQNAPWA
result: 'Завершено через декомпозицию и 8 коммитов: 5bb8211, 8bb2b3a, 0f4b5d4, 3b01113, bf53b64, 9cbeaf0, f80de79, 1319090. Внедрены атомарный lock-free PCM ring с настройкой/пребуфером/rebuffer/fade, сохранение pause/resume, честные метрики, interleaved FM без удвоения pitch, inline FmPatch, game watermark-pump, один native SFX trigger/tick, CPU continuity tests и after-fix native smoke. 8 голосов + effects: mean 6.35%, p99 12.01% бюджета; callback/pump 0 alloc/dealloc. Native Windows stops 40–100 ms: 0 underrun/repeat/ClearPcm/QueueFull; CPU 60/30/144 FPS/jitter/stalls: diff=0. Workspace 537 passed, clippy/fmt и game/editor native smoke зелёные. Полные отчёты в результатах листовых подзадач и `target/audio-diagnostics/stutter-after/stutter_after_metrics.json`.'
created_at: 2026-12-31T09:47:07.4374562Z
updated_at: 2027-01-01T15:15:37.2585033Z
completed_at: 2027-01-01T15:15:37.2585033Z
reopened_at: 2027-01-01T13:24:31.1237049Z
deleted_at: null
---

По результатам диагностики заиканий исправить архитектуру вывода и наполнения буфера: предпочтительно синтез напрямую в audio callback (pull-модель с фиксированными предвыделенными буферами, без аллокаций, мьютексов и системных вызовов) либо lock-free кольцевой буфер с достаточным запасом и плавным восстановлением; исключить повторную выдачу старых сэмплов и резкие сбросы очереди; выставлять адекватный размер буфера устройства и согласованную частоту дискретизации; обеспечить, чтобы эффекты (delay/reverb/distortion) и лимит голосов не вызывали пиков превышения бюджета callback. Вести счётчики underrun/переполнения и времени рендера блока. Критерий: синтез 8 музыкальных голосов + эффектов укладывается в долю бюджета аудиоблока с большим запасом; отсутствие аллокаций и блокировок в audio callback подтверждено тестом/проверкой; на unit/интеграционном уровне очередь не иссякает при штатной и кратковременно замедленной игровой петле.
