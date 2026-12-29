---
schema: 1
id: SUB-01MB21WPWVBK9VJK62W1M0MTQF
kind: subtask
title: Реализовать векторные частицы и эмиттеры с бюджетами
priority: 20
parent: TSK-01MB1KNEKC7RXR3WJPF623NC62
result: Добавлен crates/syringa-p/src/particles.rs, коммит fbc9148. ParticleSystem работает на fixed ticks с изолированным seedable xorshift RNG; профили Shot/Explosion/Hit/Ambient/Telegraph создают lines/triangles/circles/open arcs, lifetime/velocity/gravity/rotation и runtime draw. Есть fixed-tick эмиттеры (до 64), world/UI бюджеты с жёсткими верхними лимитами 512/128, dropped counter, intensity и reduced_motion. Decorative particles отключаются при intensity=0; Telegraph сохраняет число/альфу и вытесняет декоративные при заполненном бюджете. Шесть тестов покрывают детерминизм, лимиты, telegraph priority, reduced motion, cadence/lifetime и finite vector tessellation. Все стандартные проверки прошли, 150 тестов.
created_at: 2026-12-29T23:24:13.5956681Z
updated_at: 2026-12-29T23:27:34.0546776Z
completed_at: 2026-12-29T23:27:34.0546776Z
reopened_at: null
deleted_at: null
---

Добавить в syringa-p fixed-tick систему частиц с seedable RNG, lifetime/velocity, геометрическими формами и эмиттерами для выстрелов, взрывов, попаданий и окружения по DOC-01MB1TTCTZ8JMP3TX20P23GRKE. Обеспечить world/UI лимиты, приоритет telegraphs, runtime intensity и детерминизм без влияния на игровой RNG.

<!-- tasking-decompose:fingerprint=33f0c8455916155d15dd5655c5fc2ce39f7fdaa786879b1171f022698aa4d67b:index=0 -->
