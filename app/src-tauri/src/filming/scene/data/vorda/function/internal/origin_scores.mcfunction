# Координаты точки сцены — в табло: от них Nexus считает камеру дубля (film.json задаёт её от точки сцены).
execute as @e[type=minecraft:marker,tag=vorda_origin,limit=1] store result score #ox vorda.s run data get entity @s Pos[0]
execute as @e[type=minecraft:marker,tag=vorda_origin,limit=1] store result score #oy vorda.s run data get entity @s Pos[1]
execute as @e[type=minecraft:marker,tag=vorda_origin,limit=1] store result score #oz vorda.s run data get entity @s Pos[2]
