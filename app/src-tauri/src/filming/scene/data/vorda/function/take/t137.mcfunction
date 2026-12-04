# тик 137 дубля (6,85 с)
# F04 (тик 137): друг уже в образе — все уходят в закат
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp VordaMira ~-2 ~ ~-2.1 90 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp VordaTim ~-2 ~ ~-0.8 90 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp VordaLexa ~-2 ~ ~0.5 90 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp VordaKostya ~-2 ~ ~1.8 90 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp VordaZhenya ~-2 ~ ~3.1 90 0
scoreboard players set VordaLexa vorda.look 1
execute as VordaLexa at @s run particle minecraft:totem_of_undying ~ ~1 ~ 0.4 0.8 0.4 0.5 90
player VordaTim move forward
player VordaLexa move forward
player VordaMira move forward
player VordaKostya move forward
player VordaZhenya move forward
