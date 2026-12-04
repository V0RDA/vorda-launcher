# /function vorda:clear_hints — убрать подписи и цветные метки перед чистовыми дублями
kill @e[type=minecraft:text_display,tag=vorda_hint]
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run fill ~-16 ~ ~-10 ~10 ~ ~10 minecraft:air replace minecraft:lime_carpet
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run fill ~-16 ~ ~-10 ~10 ~ ~10 minecraft:air replace minecraft:light_blue_carpet
tellraw @s {"text":"VORDA Съёмка: метки убраны. Вернуть — /function vorda:hints","color":"gray"}
