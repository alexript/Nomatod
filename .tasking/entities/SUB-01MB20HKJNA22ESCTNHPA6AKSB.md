---
schema: 1
id: SUB-01MB20HKJNA22ESCTNHPA6AKSB
kind: subtask
title: Реализовать иерархический риг и animation state machine
priority: 20
parent: TSK-01MB1KNECBR8KAZD4EY85B1S6P
result: 'Добавлен syringa_p::animation по DOC-01MB1TTCTZ8JMP3TX20P23GRKE (раздел 12): Rig/Bone с VectorPath parts и parent chain world transforms, KeyPose/AnimationClip, fixed-tick Animator, crossfade, loop/nonloop и AnimationEventKind Takeoff/Land/Attack/Hit/Custom. Playback event_index предотвращает повторы на held final frame и повторяет события только в новом loop. Добавлены 4 unit-теста: parent vector child, key interpolation, once-per-loop/held events, crossfade. Пройдены fmt, Clippy -D warnings и cargo test --workspace (127 passed).'
created_at: 2026-12-29T23:00:41.1734587Z
updated_at: 2026-12-29T23:03:31.6767839Z
completed_at: 2026-12-29T23:03:31.6767839Z
reopened_at: null
deleted_at: null
---

Следуя DOC-01MB1TTCTZ8JMP3TX20P23GRKE (раздел 12), добавить Bone/Rig, параметрические VectorPath parts, KeyPose/AnimationClip, fixed-tick playback, crossfade, looping и события takeoff/land/attack/hit. Добавить unit-тесты иерархии, интерполяции и событий.

<!-- tasking-decompose:fingerprint=3f4f939114be6d9f8730d265ead3ce4c89db06f45350b418dab5f1c532a218f3:index=0 -->
