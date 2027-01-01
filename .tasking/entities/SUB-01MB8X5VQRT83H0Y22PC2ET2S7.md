---
schema: 1
id: SUB-01MB8X5VQRT83H0Y22PC2ET2S7
kind: subtask
title: Реализовать mouse editing в Sequencer с drag и undo/redo
priority: 30
parent: TSK-01MB8J7TRMSSW9VJJZHRS53P9G
depends_on:
    - SUB-01MB8X5VQRT83H0Y22PBD3XTXR
result: Коммит 72adb10 Add mouse editing to the sequencer grid. Общий PointerDispatcher расширен SequencerCell/SequencerNote/SequencerDuration и SecondaryClick. Единый SequencerGridGeometry повторяет production grid_window/layout для logical↔cell mapping. Левый click выбирает track/tick и добавляет ноту в empty cell; click по ноте выбирает, правый удаляет. Drag по телу перемещает по tick, за правый край меняет duration, Shift+drag вертикально меняет velocity. Проект изменяется один раз на DragEnd через существующие move_note/set_note_duration/set_note_velocity, поэтому один Ctrl+Z откатывает весь drag, Ctrl+Y повторяет; Esc cancel не меняет проект. Plain wheel двигает tick cursor/scroll, Shift+wheel (включая horizontal mapping) меняет grid_visible_steps 1..64; keyboard/gamepad поведение не изменено. Добавлены CPU/headless тесты CRUD, selection/focus, move/duration/velocity, wheel/zoom, undo/redo, Esc cancel и finite UI. AGENTS.md обновлён. Пройдены fmt/diff check, clippy --workspace --all-targets -D warnings, cargo test --workspace -- --test-threads=1 (252 Nomatod + 6 bin, 78 editor, 196 engine, integration/doc tests) и editor native --window-smoke (24 кадра, native_audio=true). git status чистый.
created_at: 2027-01-01T15:16:31.6086042Z
updated_at: 2027-01-01T18:14:24.4096845Z
completed_at: 2027-01-01T18:14:24.4096845Z
reopened_at: null
deleted_at: null
---

Третья часть TSK-01MB8J7TRMSSW9VJJZHRS53P9G. Использовать общий pointer dispatcher: выбор дорожки/ячейки, постановка/снятие нот, перемещение, длительность и velocity drag, wheel scroll/zoom, selection/focus, Esc cancel и существующий undo/redo. Не менять поведение без мыши. Добавить детерминированные unit/headless тесты mapping и mouse правок. Проверки editor package + workspace, коммит.

<!-- tasking-decompose:fingerprint=7b96e14b8e5f511a817b268555e0ea7f812935b244a2d5b7141227010fb0892c:index=2 -->
