---
schema: 1
id: SUB-01MB2ASP3YH1RDZ76BZR6S98PM
kind: subtask
title: Подключить FM SFX к AudioOutput и добавить smoke
priority: 20
parent: TSK-01MB1KYBWFBTZVYQVYFA9VQ54A
depends_on:
    - SUB-01MB2ASP3YH1RDZ76BZQ3T79E8
created_at: 2026-12-30T01:59:51.6783604Z
updated_at: 2026-12-30T01:59:51.6783604Z
completed_at: null
reopened_at: null
deleted_at: null
---

Добавить передачу произвольного FmPatch и выбранного FmNoteId в AudioOutput. Подключить команды SfxDirector к FmSynth/AudioOutput, добавить --audio-sfx-smoke: различимые ключевые события, частые звуки с cooldown/лимитом, остановка one-shot голосов, bounded finite output и реальное воспроизведение без аудиофайлов.

<!-- tasking-decompose:fingerprint=c49483bd19b94f11c1df4b7bee4d20de512f4b70c18f50884225607b51677027:index=1 -->
