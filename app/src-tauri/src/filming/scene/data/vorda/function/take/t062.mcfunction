# тик 62 дубля (3,10 с)
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] if block ~2 ~ ~ minecraft:spruce_door[open=false] run function vorda:take/door_open
player vordalexa move forward
