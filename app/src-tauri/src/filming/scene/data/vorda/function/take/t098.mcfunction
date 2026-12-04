# тик 98 дубля (4,90 с)
# F03 (тик 98): Tim отходит в сторону, за ним — компания; Lexa выходит на порог
player Tim move left
scoreboard players set Lexa vorda.dance 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp Lexa ~0.9 ~ ~2.2 90 0
