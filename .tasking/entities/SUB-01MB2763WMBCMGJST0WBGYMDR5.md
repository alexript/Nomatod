---
schema: 1
id: SUB-01MB2763WMBCMGJST0WBGYMDR5
kind: subtask
title: Реализовать дронов и лимиты Ivo
priority: 20
parent: TSK-01MB1KRDXJFDNWEKVPF127CFFK
result: 'Добавлена механика Ivo, коммит 3214bfd. IvoProfile: HP105/run7.5/accel50/air0.55/jump12/Mechanical, drone hive Electric compatibility1.20. RoboticistCombat развёртывает максимум 2 drones (battery20 каждый), lifetime600, recall, follow/target steering через CollisionWorld.move_body и Electric projectiles каждые30 ticks через CombatWorld. Drones не добавляют solid colliders и не блокируют путь игрока. События Deployed/LimitRejected/Fired/Expired/Recalled доступны UI/VFX/audio. Четыре теста покрывают профиль, лимит/battery/recall, hit+player path, wall collision+expiration. Все стандартные проверки и 196 тестов прошли.'
created_at: 2026-12-30T00:56:44.6925546Z
updated_at: 2026-12-30T00:58:49.8794786Z
completed_at: 2026-12-30T00:58:49.8794786Z
reopened_at: null
deleted_at: null
---

Добавить IvoProfile по DOC-01MB1TN8CGKB5CP462DQTQPMDZ, развёртывание максимум двух drones с battery/lifetime/recall, kinematic collision movement без blocking player, следование к цели и Electric projectiles через CombatWorld.

<!-- tasking-decompose:fingerprint=ccf3c81a24fcb5df1053df76787964870f2b32e4f22e3fe8a47e333b90477ed8:index=0 -->
