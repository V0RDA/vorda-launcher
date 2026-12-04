# /function vorda:hints — вернуть метки и подписи (если убрал их и забыл, где стоять)
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run function vorda:build/hints
