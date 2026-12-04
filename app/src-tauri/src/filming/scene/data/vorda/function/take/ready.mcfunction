# Ждём ботов: Carpet создаёт их не сразу (спрашивает профиль ника). До 15 с.
scoreboard players add #wait vorda.s 1
execute if entity @a[name=vordatim] if entity @a[name=vordalexa] if entity @a[name=vordamira] if entity @a[name=vordakostya] if entity @a[name=vordazhenya] run return run function vorda:take/go
execute if score #wait vorda.s matches 30.. run return run function vorda:take/missing
schedule function vorda:take/ready 10t replace
