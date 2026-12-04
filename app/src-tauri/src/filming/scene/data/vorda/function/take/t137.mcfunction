# тик 137 дубля (6,85 с)
# F04 (тик 137): друг уже в образе — все уходят в закат
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp Mira ~-2 ~ ~-2.1 90 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp Tim ~-2 ~ ~-0.8 90 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp Lexa ~-2 ~ ~0.5 90 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp Kostya ~-2 ~ ~1.8 90 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp Zhenya ~-2 ~ ~3.1 90 0
scoreboard players set Lexa vorda.look 1
execute as Lexa at @s run particle minecraft:totem_of_undying ~ ~1 ~ 0.4 0.8 0.4 0.5 90
player Tim move forward
player Lexa move forward
player Mira move forward
player Kostya move forward
player Zhenya move forward
