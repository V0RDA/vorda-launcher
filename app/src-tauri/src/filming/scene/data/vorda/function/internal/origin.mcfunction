# Точка сцены: 0 0 на поверхности (мир суперплоский, но высоту берём из карты высот — так надёжнее).
execute positioned 0 0 0 positioned over motion_blocking_no_leaves run summon minecraft:marker ~ ~ ~ {Tags:["vorda_origin"]}
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run forceload add ~-44 ~-24 ~19 ~24
execute at @e[type=minecraft:marker,tag=vorda_origin,limit=1] run setworldspawn ~-4 ~ ~ -90
function vorda:internal/origin_scores
scoreboard players set #origin vorda.s 1
execute unless score #scene vorda.s matches 0.. run scoreboard players set #scene vorda.s 0
