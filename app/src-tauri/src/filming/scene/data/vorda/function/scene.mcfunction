# /function vorda:scene — построить сцену заново: поляна, дом друга, деревья, метки. Все встают по местам.
# Точки сцены нет (её убили /kill) — tick поставит новую и построит сцену сам через пару секунд.
execute unless entity @e[type=minecraft:marker,tag=vorda_origin] run tellraw @s {"text":"VORDA Съёмка: ставим точку сцены — сцена построится через пару секунд.","color":"yellow"}
execute unless entity @e[type=minecraft:marker,tag=vorda_origin] run scoreboard players set #scene vorda.s 0
execute unless entity @e[type=minecraft:marker,tag=vorda_origin] run scoreboard players set #origin vorda.s 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run function vorda:build/all
execute if entity @e[type=minecraft:marker,tag=vorda_origin] run scoreboard players set #scene vorda.s 1
execute if entity @e[type=minecraft:marker,tag=vorda_origin] run function vorda:reset
