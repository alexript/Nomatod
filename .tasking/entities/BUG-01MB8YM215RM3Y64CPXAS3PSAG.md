---
schema: 1
id: BUG-01MB8YM215RM3Y64CPXAS3PSAG
kind: bug
title: Подключить редактор и игру к audio worker без устаревшего backlog
priority: 30
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
depends_on:
    - BUG-01MB8YM215RM3Y64CPXAHE860F
result: 'Коммит 2b735b1 Move native audio production off the UI thread. Editor native LiveAudioCore+AudioOutput перенесены в NativeLiveAudio поверх syringa-p AudioWorker; UI отправляет project/transport/fx/SFX/audition/demo commands и потребляет latest PCM/state snapshots, offline advance/export сохранены. ApplicationAudio native worker владеет GameFeedback+AudioOutput, выполняет watermark music pump, menu/gameplay/step/settings и finite SFX; UI pump только читает overlay/metrics. Диагностические tap/FM/pause переведены на bounded request-response. Добавлены generation-tracked pending cues и immediate desired pause-state. CallbackBlockStats получил cumulative pcm_consumed_samples/frames с lock-free атомикой. Новый `cargo run -p syringa-audio-editor -- --overview-audio-smoke` выполняет 120 реальных тяжёлых Overview кадров и пишет target/audio-diagnostics/overview-worker/native_overview_smoke.json: played=17.160 s/wall=17.143 s steady-state, produced=846784, consumed=830400, queued=16384, accounting error=0, 0 underrun/rebuffer/repeats/stream/pump/budget errors; 125 snapshots, 997 coalesced, channel capacity=1. Игровой operator-menu-smoke: 120 frames, 0 underrun/rebuffer/budget/stream/pump errors. Полные fmt/diff check, clippy --workspace --all-targets -D warnings и cargo test --workspace -- --test-threads=1 зелёные: Nomatod 252 unit + 6 bin + integration, editor 72 unit + integration, engine 196 unit + integration + 4 doctests. AGENTS.md обновлён worker lifecycle, offline paths, consumed metrics и diagnostic commands.'
created_at: 2027-01-01T15:41:45.3816275Z
updated_at: 2027-01-01T17:25:29.4444325Z
completed_at: 2027-01-01T17:25:29.4444325Z
reopened_at: null
deleted_at: null
---

Вторая часть BUG-01MB8XWK7WN5DH938HK9S7927M, зависит от worker в syringa-p. Подключить syringa-audio-editor и ApplicationAudio к общему engine API: приложения передают команды/партитуры и читают актуальные snapshots, не выполняют synthesis/pump на render-потоке. Сохранить finite audition, pause/resume, resource-e2e и offline smoke. Ограничить/сделать latest-only визуальные данные так, чтобы STFT и Overview refresh не блокировали worker. Обновить AGENTS.md с новым жизненным циклом и диагностической командой. Добавить повторяемый CPU/native Overview stress-smoke с интенсивной отрисовкой, метриками underrun/repeats/tempo/latest snapshots. Коммит.

<!-- tasking-decompose:fingerprint=5429adfe825e9edcaf49b24509dd108f427d97f790ffb16884c153a1af85b41d:index=1 -->
