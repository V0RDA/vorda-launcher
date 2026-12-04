# Новый игрок (as @s at @s). Роль навсегда (теги хранятся в мире): первый — ты, второй — друг, дальше — компания.
execute if function vorda:bot/is_actor run return run function vorda:bot/join
tag @s add vorda_seen
execute unless entity @a[tag=vorda_host] run tag @s add vorda_host
execute if entity @s[tag=!vorda_host] unless entity @a[tag=vorda_friend] run tag @s add vorda_friend
execute if entity @s[tag=!vorda_host,tag=!vorda_friend] run tag @s add vorda_crew
gamemode adventure @s
function vorda:internal/place_me
execute if entity @s[tag=vorda_host] run tellraw @s ["",{"text":"VORDA Съёмка","color":"gold","bold":true},{"text":" · ты у двери друга. Зелёные коврики — где стоять, голубые — где камера. Позови друга из лаунчера (VORDA Link), он появится в доме.","color":"white"}]
execute if entity @s[tag=vorda_host] run function vorda:help
execute if entity @s[tag=vorda_friend] run tellraw @s ["",{"text":"VORDA Съёмка","color":"gold","bold":true},{"text":" · ты друг: ты в своём доме. Когда постучат — открой дверь (ПКМ) и выгляни.","color":"white"}]
execute if entity @s[tag=vorda_crew] run tellraw @s ["",{"text":"VORDA Съёмка","color":"gold","bold":true},{"text":" · ты в компании: встань на зелёный коврик на поляне, наденьте образы Мастерской и танцуйте вместе.","color":"white"}]
