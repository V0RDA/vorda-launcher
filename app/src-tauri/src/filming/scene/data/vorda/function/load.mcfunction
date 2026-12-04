# VORDA Съёмка: правила мира при каждой загрузке (и после /reload).
# Сцену строит tick — когда участок вокруг точки 0 0 прогружен (см. internal/origin).
scoreboard objectives add vorda.s dummy
scoreboard objectives add vorda.n dummy
# образ (0 — обычный, 1 — яркий), танец (номер из film.json) и тик его начала — их читает Nexus на ПК хозяина
scoreboard objectives add vorda.look dummy
scoreboard objectives add vorda.dance dummy
scoreboard objectives add vorda.dt dummy
difficulty peaceful
gamerule doDaylightCycle false
gamerule doWeatherCycle false
gamerule doMobSpawning false
gamerule doPatrolSpawning false
gamerule doTraderSpawning false
gamerule doInsomnia false
gamerule disableRaids true
gamerule doFireTick false
gamerule mobGriefing false
gamerule fallDamage false
gamerule keepInventory true
gamerule doImmediateRespawn true
gamerule announceAdvancements false
gamerule commandBlockOutput false
gamerule spawnRadius 0
weather clear
