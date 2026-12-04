# Поставить игрока (@s) на его метку. Ты: на тропинке лицом к двери; друг: в доме за дверью; компания: на поляне.
# Боты-актёры ждут за домом, их расставляет дубль (vorda:take).
execute if entity @s[tag=vorda_bot] run return run function vorda:bot/park
execute if entity @s[tag=vorda_crew] unless score @s vorda.n matches 1.. run function vorda:internal/crew_index
execute if entity @s[tag=vorda_host] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp @s ~-3.5 ~ ~0.5 -90 0
execute if entity @s[tag=vorda_friend] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp @s ~3.5 ~ ~0.5 90 0
execute if entity @s[tag=vorda_crew,scores={vorda.n=1}] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp @s ~-5.5 ~ ~0.5 -90 0
execute if entity @s[tag=vorda_crew,scores={vorda.n=2}] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp @s ~-4.5 ~ ~-1.5 -80 0
execute if entity @s[tag=vorda_crew,scores={vorda.n=3}] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp @s ~-4.5 ~ ~2.5 -100 0
execute if entity @s[tag=vorda_crew,scores={vorda.n=4..}] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp @s ~-6.5 ~ ~1.5 -90 0
gamemode adventure @s
