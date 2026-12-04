# Бот-актёр только что вошёл (as @s at @s): роль по нику — вместо очереди «первый — ты, второй — друг».
tag @s add vorda_seen
tag @s add vorda_bot
execute if entity @s[name=VordaTim] run tag @s add vorda_hero
execute if entity @s[name=VordaLexa] run tag @s add vorda_friend
execute if entity @s[name=VordaMira] run tag @s add vorda_crew
execute if entity @s[name=VordaKostya] run tag @s add vorda_crew
execute if entity @s[name=VordaZhenya] run tag @s add vorda_crew
execute if entity @s[name=VordaMira] run scoreboard players set @s vorda.n 1
execute if entity @s[name=VordaKostya] run scoreboard players set @s vorda.n 2
execute if entity @s[name=VordaZhenya] run scoreboard players set @s vorda.n 3
scoreboard players set @s vorda.look 0
scoreboard players set @s vorda.dance 0
function vorda:bot/park
