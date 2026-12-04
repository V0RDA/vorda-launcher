# Старт дубля (тик 0). Все люди — зрители (камера — у хозяина), актёры — на исходных.
function vorda:internal/origin_scores
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp vordatim ~-4.5 ~ ~0.5 -90 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp vordalexa ~3.5 ~ ~0.5 90 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp vordamira ~13.5 ~ ~-1.5 -90 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp vordakostya ~13.5 ~ ~0.5 -90 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp vordazhenya ~13.5 ~ ~2.5 -90 0
player vordatim stop
player vordalexa stop
player vordamira stop
player vordakostya stop
player vordazhenya stop
scoreboard players set @a[tag=vorda_bot] vorda.dance 0
scoreboard players set @a[tag=vorda_bot] vorda.look 0
scoreboard players set #dressed vorda.s 0
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run summon minecraft:interaction ~1.85 ~0.1 ~0.5 {width:0.4f,height:1.8f,Tags:["vorda_knock"]}
tag @a[tag=vorda_seen,tag=!vorda_bot] add vorda_camera
gamemode spectator @a[tag=vorda_camera]
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp @a[tag=vorda_camera] ~-3 ~1.5 ~5 -132 5
execute store result score #t0 vorda.s run time query gametime
scoreboard players set #cam vorda.s 9
schedule function vorda:take/t010 10t replace
schedule function vorda:take/t036 36t replace
schedule function vorda:take/t040 40t replace
schedule function vorda:take/t047 47t replace
schedule function vorda:take/t055 55t replace
schedule function vorda:take/t059 59t replace
schedule function vorda:take/t062 62t replace
schedule function vorda:take/t066 66t replace
schedule function vorda:take/t090 90t replace
schedule function vorda:take/t092 92t replace
schedule function vorda:take/t098 98t replace
schedule function vorda:take/t108 108t replace
schedule function vorda:take/t128 128t replace
schedule function vorda:take/t137 137t replace
schedule function vorda:take/t196 196t replace
schedule function vorda:take/t200 200t replace
tellraw @a[tag=!vorda_camera] {"text":"VORDA Съёмка: мотор!","color":"gold"}
