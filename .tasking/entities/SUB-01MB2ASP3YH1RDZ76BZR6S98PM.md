---
schema: 1
id: SUB-01MB2ASP3YH1RDZ76BZR6S98PM
kind: subtask
title: Подключить FM SFX к AudioOutput и добавить smoke
priority: 20
parent: TSK-01MB1KYBWFBTZVYQVYFA9VQ54A
depends_on:
    - SUB-01MB2ASP3YH1RDZ76BZQ3T79E8
result: '`AudioOutput` поддерживает произвольный boxed `FmPatch` и выбранный `FmNoteId`; прежние FM presets направляются в Music, patch SFX — в отдельный `FmSynth` на Sfx bus, StopFm освобождает обе. `SfxDirector` команды/tick подключены к `FmSynth` и `AudioOutput`; Box выделяется на игровом потоке и сохраняет компактную очередь. Добавлен `--audio-sfx-smoke`: все 19 звуков и нагрузка 240 событиями, chunk-invariant finite/bounded output, различимые шесть атак и UI/ключевые события, лимит 4 голоса, release. Статистика: 62 triggered, 197 suppressed, 36 stolen, 22 expired. Все 19 сигналов воспроизведены на реальном устройстве 48 кГц через Sfx bus. Audio effects, FM и audio smoke также прошли. Полные проверки: fmt, Clippy `-D warnings`, 214 тестов. Коммит: `48c69b2 feat: stream generated FM sound effects`.'
created_at: 2026-12-30T01:59:51.6783604Z
updated_at: 2026-12-30T02:12:09.5310278Z
completed_at: 2026-12-30T02:12:09.5310278Z
reopened_at: null
deleted_at: null
---

Добавить передачу произвольного FmPatch и выбранного FmNoteId в AudioOutput. Подключить команды SfxDirector к FmSynth/AudioOutput, добавить --audio-sfx-smoke: различимые ключевые события, частые звуки с cooldown/лимитом, остановка one-shot голосов, bounded finite output и реальное воспроизведение без аудиофайлов.

<!-- tasking-decompose:fingerprint=c49483bd19b94f11c1df4b7bee4d20de512f4b70c18f50884225607b51677027:index=1 -->
