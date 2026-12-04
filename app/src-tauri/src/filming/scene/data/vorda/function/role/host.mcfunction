# Сделать @s «тобой» (стучит в дверь). Прежний «ты» уходит в компанию.
tag @a[tag=vorda_host] add vorda_crew
tag @a remove vorda_host
tag @s remove vorda_friend
tag @s remove vorda_crew
tag @s add vorda_host
tag @s add vorda_seen
function vorda:internal/place_me
