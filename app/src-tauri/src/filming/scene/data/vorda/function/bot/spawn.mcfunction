# Боты-актёры (мод Carpet, /player): кого нет — появляется за домом (с камер не видно), режим «Приключение».
execute unless entity @a[name=Tim] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run player Tim spawn at ~12.5 ~ ~-1.5 facing -90 0 in minecraft:overworld in adventure
execute unless entity @a[name=Lexa] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run player Lexa spawn at ~12.5 ~ ~0.5 facing -90 0 in minecraft:overworld in adventure
execute unless entity @a[name=Mira] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run player Mira spawn at ~13.5 ~ ~-1.5 facing -90 0 in minecraft:overworld in adventure
execute unless entity @a[name=Kostya] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run player Kostya spawn at ~13.5 ~ ~0.5 facing -90 0 in minecraft:overworld in adventure
execute unless entity @a[name=Zhenya] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run player Zhenya spawn at ~13.5 ~ ~2.5 facing -90 0 in minecraft:overworld in adventure
