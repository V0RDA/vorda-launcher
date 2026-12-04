# 1) первый запуск: точка сцены у 0 0 (на поверхности) и вечная прогрузка участка. Флаг в табло, а не поиск
#    маркера: после перезахода сущности грузятся на несколько тиков позже чанков — второй маркер не нужен.
execute unless score #origin vorda.s matches 1 if loaded 0 0 0 run function vorda:internal/origin
# 2) участок прогружен — строим сцену (один раз; заново — /function vorda:scene)
execute unless score #scene vorda.s matches 1.. at @e[type=minecraft:marker,tag=vorda_origin,limit=1] if loaded ~-44 ~ ~-24 if loaded ~19 ~ ~-24 if loaded ~-44 ~ ~24 if loaded ~19 ~ ~24 run function vorda:scene
# 3) новые игроки: первый — ты (у двери), второй — друг (в доме), остальные — компания
execute if score #scene vorda.s matches 1.. as @a[tag=!vorda_seen] at @s run function vorda:internal/join
