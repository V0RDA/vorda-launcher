# Ждём ботов: Carpet создаёт их не сразу (спрашивает профиль ника). До 15 с.
scoreboard players add #wait vorda.s 1
execute if entity @a[name=Tim] if entity @a[name=Lexa] if entity @a[name=Mira] if entity @a[name=Kostya] if entity @a[name=Zhenya] run return run function vorda:take/go
execute if score #wait vorda.s matches 30.. run return run tellraw @a {"text":"VORDA Съёмка: актёры не появились за 15 с. Нужен мод Carpet — он стоит в сборке «VORDA Съёмка»; переустанови её ссылкой из VORDA-Съёмка.cmd.","color":"red"}
schedule function vorda:take/ready 10t replace
