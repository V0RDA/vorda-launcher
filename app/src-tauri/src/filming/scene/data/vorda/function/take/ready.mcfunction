# Ждём ботов: Carpet создаёт их не сразу (спрашивает профиль ника). До 15 с.
scoreboard players add #wait vorda.s 1
execute if entity @a[name=VordaTim] if entity @a[name=VordaLexa] if entity @a[name=VordaMira] if entity @a[name=VordaKostya] if entity @a[name=VordaZhenya] run return run function vorda:take/go
execute if score #wait vorda.s matches 30.. run return run function vorda:take/missing
schedule function vorda:take/ready 10t replace
