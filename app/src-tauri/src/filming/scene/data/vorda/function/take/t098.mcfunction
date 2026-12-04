# тик 98 дубля (4,90 с)
# F03 (тик 98): vordatim отходит в сторону, за ним — компания; vordalexa выходит на порог
player vordatim move left
scoreboard players set vordalexa vorda.dance 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp vordalexa ~0.9 ~ ~2.2 90 0
