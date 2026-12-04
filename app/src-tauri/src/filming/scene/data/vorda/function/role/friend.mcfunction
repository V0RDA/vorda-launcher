# Сделать @s «другом» (в доме, открывает дверь). Прежний друг уходит в компанию.
tag @a[tag=vorda_friend] add vorda_crew
tag @a remove vorda_friend
tag @s remove vorda_host
tag @s remove vorda_crew
tag @s add vorda_friend
tag @s add vorda_seen
function vorda:internal/place_me
