# /function vorda:reset — новый дубль: дверь закрыта, золотой час, ясно, все на своих метках.
function vorda:take/cancel
tag @a remove vorda_camera
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run function vorda:build/door
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run kill @e[type=!minecraft:player,type=!minecraft:marker,type=!minecraft:text_display,distance=..70]
time set 11700
weather clear
execute as @a[tag=vorda_seen] run function vorda:internal/place_me
tellraw @a {"text":"VORDA Съёмка: все на местах — можно снимать новый дубль.","color":"gold"}
