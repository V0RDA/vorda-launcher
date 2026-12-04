# Конец дубля: камера отдаёт вид, люди — на свои метки.
scoreboard players set #cam vorda.s 0
kill @e[type=minecraft:interaction,tag=vorda_knock]
tag @a remove vorda_camera
execute as @a[tag=vorda_seen,tag=!vorda_bot] run function vorda:internal/place_me
tellraw @a ["",{"text":"VORDA Съёмка: стоп, снято. ","color":"gold"},{"text":"[ещё дубль]","color":"aqua","clickEvent":{"action":"run_command","value":"/function vorda:take"}}]
