# тик 137 дубля (6,85 с)
# F04 (тик 137): друг уже в образе — все уходят в закат
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp vordamira ~-2 ~ ~-2.1 90 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp vordatim ~-2 ~ ~-0.8 90 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp vordalexa ~-2 ~ ~0.5 90 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp vordakostya ~-2 ~ ~1.8 90 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp vordazhenya ~-2 ~ ~3.1 90 0
scoreboard players set vordalexa vorda.look 1
execute as vordalexa at @s run particle minecraft:totem_of_undying ~ ~1 ~ 0.4 0.8 0.4 0.5 90
player vordatim move forward
player vordalexa move forward
player vordamira move forward
player vordakostya move forward
player vordazhenya move forward
