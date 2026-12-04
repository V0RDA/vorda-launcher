# Боты-актёры (мод Carpet, /player): кого нет — появляется за домом (с камер не видно), режим «Приключение».
execute unless entity @a[name=VordaTim] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run player VordaTim spawn at ~12.5 ~ ~-1.5 facing -90 0 in minecraft:overworld in adventure
execute unless entity @a[name=VordaLexa] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run player VordaLexa spawn at ~12.5 ~ ~0.5 facing -90 0 in minecraft:overworld in adventure
execute unless entity @a[name=VordaMira] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run player VordaMira spawn at ~13.5 ~ ~-1.5 facing -90 0 in minecraft:overworld in adventure
execute unless entity @a[name=VordaKostya] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run player VordaKostya spawn at ~13.5 ~ ~0.5 facing -90 0 in minecraft:overworld in adventure
execute unless entity @a[name=VordaZhenya] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run player VordaZhenya spawn at ~13.5 ~ ~2.5 facing -90 0 in minecraft:overworld in adventure
