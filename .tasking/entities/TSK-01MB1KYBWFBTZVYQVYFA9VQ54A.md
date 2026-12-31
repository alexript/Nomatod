---
schema: 1
id: TSK-01MB1KYBWFBTZVYQVYFA9VQ54A
kind: task
title: Создать FM-звуки интерфейса и игровых событий
priority: 20
parent: STO-01MB1KJWQX4YB0F0VQQE5HGMCJ
depends_on:
    - TSK-01MB1KY9NCHHG38BZS0TSW0NC8
    - TSK-01MB1KYA4D0JZCETCQG5AAKS0V
related_to:
    - TSK-01MB5QY19X2RJPQJRSE1DKHE25
    - TSK-01MB5QZBF6M23VYY7EVNZWJS0J
result: 'FM-звуки интерфейса и игровых событий реализованы коммитами `594de93` и `48c69b2`. Каталог содержит 19 generator-defined сигналов, включая шесть различимых атак, движение, попадания, взрывы, экипировку, смерть, босса, эвакуацию и UI. SfxDirector обеспечивает deterministic variation, cooldown, приоритеты и фиксированную полифонию. AudioOutput передаёт произвольные patch/ID и использует отдельную Sfx FM-шину. `--audio-sfx-smoke` подтверждает bounded chunk-invariant звук, отсутствие роста голосов, release и реальное воспроизведение всех сигналов; прежние audio/effects/FM smoke прошли. Все критерии выполнены: fmt, Clippy `-D warnings`, 214 тестов.'
created_at: 2026-12-29T19:20:27.7916154Z
updated_at: 2026-12-31T09:49:00.3621278Z
completed_at: 2026-12-30T02:12:09.5310278Z
reopened_at: null
deleted_at: null
---

Синтезировать инструкциями генератора звуки движения, прыжка, атак шести специализаций, попаданий, взрывов, подбора, экипировки, смерти, боссов, эвакуации и UI. Добавить лимиты одновременных голосов и вариативность без аудиофайлов. Критерий: ключевые события слышно различать, частые звуки не перегружают микс и не вызывают неограниченный рост голосов.
