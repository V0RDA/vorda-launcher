# тик 98 дубля (4,90 с)
# F03 (тик 98): VordaTim отходит в сторону, за ним — компания; VordaLexa выходит на порог
player VordaTim move left
scoreboard players set VordaLexa vorda.dance 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp VordaLexa ~0.9 ~ ~2.2 90 0
