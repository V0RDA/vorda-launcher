# Поставить игрока (@s) на его метку. Ты: на тропинке лицом к двери; друг: в доме за дверью; компания: на поляне.
execute if entity @s[tag=vorda_crew] unless score @s vorda.n matches 1.. run function vorda:internal/crew_index
execute if entity @s[tag=vorda_host] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp @s ~-4 ~ ~ -90 0
execute if entity @s[tag=vorda_friend] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp @s ~3 ~ ~ 90 0
execute if entity @s[tag=vorda_crew,scores={vorda.n=1}] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp @s ~-6 ~ ~ -90 0
execute if entity @s[tag=vorda_crew,scores={vorda.n=2}] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp @s ~-5 ~ ~-2 -80 0
execute if entity @s[tag=vorda_crew,scores={vorda.n=3}] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp @s ~-5 ~ ~2 -100 0
execute if entity @s[tag=vorda_crew,scores={vorda.n=4..}] at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run tp @s ~-7 ~ ~1 -90 0
gamemode adventure @s
