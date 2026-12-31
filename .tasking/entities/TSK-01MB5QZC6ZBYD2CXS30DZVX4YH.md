---
schema: 1
id: TSK-01MB5QZC6ZBYD2CXS30DZVX4YH
kind: task
title: Расширить FM-синтез, библиотеку тембров и выразительные параметры голосов
priority: 30
parent: STO-01MB5QWNEATYJS8FV7D3P4CMNZ
depends_on:
    - TSK-01MB5QXYK89ZSH28VK0K1CJQBB
result: |-
    В syringa-p расширены FM-синтез, библиотека тембров и выразительные параметры голосов (коммит 55894e1).
    (1) Тембры: набор FmPreset::ALL из 14 различимых пресетов — Bass, Bell, Lead (сохранены), PunchBass, SynthBass, Brass, Reed, ElectricPiano, Pad, Pluck, Kick, Hat, Snare, Tom, с конструкторами FmPatch::*. В FmOperator добавлен noise_level (детерминированный xorshift-шум оператора для перкуссии).
    (2) Выразительные параметры FmPatch: lfo (LfoSettings: rate_hz, vibrato_cents, tremolo_depth, delay_seconds — плавный вход после задержки), pitch_envelope (PitchEnvelope: start_cents, decay_seconds — pitch-drop и глиссандо), pan (-1..=1, равномощная панорама) и sends (EffectSends: delay/reverb/distortion на голос). AudioEffects параметры и EffectSends сериализуются; ограничение feedback (<=0.85) и bypass сохранены и проверены тестом. Добавлены Serialize/Deserialize и FmPatch::validate() -> Result<(), Vec<FmPatchError>> с путями полей; FmVoice устойчив к NaN/Inf.
    (3) Полифония и стерео: FmSynth поддерживает регулируемый set_polyphony_limit, роли VoiceKind::Music/Sfx (музыкальные ноты никогда не вытесняют SFX, проверено тестами), плавный voice stealing через fade_out (8 мс) с рендером затухающего голоса, mix_stereo с шинами delay/reverb/distortion и render_stereo. AudioOutput для sfx_synth передаёт роль Sfx.
    Проверки: тесты различия нормализованных спектров всех 14 пресетов (попарная L1 > 0.2), LFO delay/vibrato/tremolo, pitch-огибающей, панорамы, посылов, SFX-защиты и плавного stealing; интеграционный тест с GlobalAlloc подтверждает 0 аллокаций в цикле note_on/stealing/mix_stereo/render_stereo/process_bus. Все 14 пресетов сериализуются в JSON и десериализуются обратно. Пройдены cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace (115 unit в syringa-p, все тесты workspace зелёные). Smoke на реальном аудиоустройстве: --fm-smoke и --audio-effects-smoke пройдены.
created_at: 2026-12-31T09:47:52.9273888Z
updated_at: 2026-12-31T10:12:36.5783787Z
completed_at: 2026-12-31T10:12:36.5783787Z
reopened_at: null
deleted_at: null
---

Недостатки 2 и 3 (движковая часть). Расширить FM-синтезатор syringa-p (crates/syringa-p/src/audio/{fm,synth}.rs) и набор тембров: (1) набор из минимум 10–12 выразительно разных инструментальных FM-патчей — басовые (резкий/панч, синт-бас), ведущие (lead, brass-like, reed/соло), гармонические (электропианино, колокольчики/bells, пэд/струнные, арпеджио-плак), FM-перкуссия (бочка/kick, тарелки/хэты, снейр/томы на шуме+модуляции); (2) LFO для вибрато/тремоло с регулируемой глубиной/частотой и задержкой, pitch envelope/глissando для ударных и эффектов, стереопанорама на голос/дорожку, индивидуальные посылы на delay/reverb/distortion для голоса или шины (сохраняя ограничение обратной связи и байпас); (3) поддержка одновременного звучания 4–8 музыкальных голосов (с настраиваемым общим лимитом полифонии, плавным voice stealing и без вытеснения SFX). Все параметры должны сериализоваться в ресурсный формат. Критерий: новые параметры патчей валидируются и синтезируют конечный нешумящий сигнал; unit-тесты подтверждают различие спектров тембров и корректную работу LFO/панорамы/посылов; аллокаций в audio callback нет.
