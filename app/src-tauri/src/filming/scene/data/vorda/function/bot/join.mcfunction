# Бот-актёр только что вошёл (as @s at @s): роль по нику — вместо очереди «первый — ты, второй — друг».
tag @s add vorda_seen
tag @s add vorda_bot
execute if entity @s[name=vordatim] run tag @s add vorda_hero
execute if entity @s[name=vordalexa] run tag @s add vorda_friend
execute if entity @s[name=vordamira] run tag @s add vorda_crew
execute if entity @s[name=vordakostya] run tag @s add vorda_crew
execute if entity @s[name=vordazhenya] run tag @s add vorda_crew
execute if entity @s[name=vordamira] run scoreboard players set @s vorda.n 1
execute if entity @s[name=vordakostya] run scoreboard players set @s vorda.n 2
execute if entity @s[name=vordazhenya] run scoreboard players set @s vorda.n 3
scoreboard players set @s vorda.look 0
scoreboard players set @s vorda.dance 0
function vorda:bot/park
