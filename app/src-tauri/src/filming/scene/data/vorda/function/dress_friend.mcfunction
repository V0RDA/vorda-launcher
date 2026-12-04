# /function vorda:dress_friend — друг «до → после»: обычный скин ↔ яркий образ (повтор — обратно).
# Образ рисует Nexus только на этом ПК и только в мире «VORDA Съёмка» (на другие ПК ничего не уходит).
execute if score #dressed vorda.s matches 1 run return run function vorda:internal/undress
scoreboard players set #dressed vorda.s 1
scoreboard players set @a[tag=vorda_friend] vorda.look 1
execute as @a[tag=vorda_friend] at @s run particle minecraft:totem_of_undying ~ ~1 ~ 0.4 0.8 0.4 0.5 90
execute as @a[tag=vorda_friend] at @s run playsound minecraft:block.amethyst_block.chime player @a ~ ~ ~ 1 1.2
tellraw @s {"text":"VORDA Съёмка: друг в ярком образе (ещё раз — обычный скин).","color":"gold"}
