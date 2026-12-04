# Снять все запланированные шаги дубля (новый дубль, reset, stop).
schedule clear vorda:take/ready
schedule clear vorda:take/t010
schedule clear vorda:take/t036
schedule clear vorda:take/t040
schedule clear vorda:take/t047
schedule clear vorda:take/t055
schedule clear vorda:take/t059
schedule clear vorda:take/t062
schedule clear vorda:take/t066
schedule clear vorda:take/t090
schedule clear vorda:take/t092
schedule clear vorda:take/t098
schedule clear vorda:take/t108
schedule clear vorda:take/t128
schedule clear vorda:take/t137
schedule clear vorda:take/t196
schedule clear vorda:take/t200
scoreboard players set #cam vorda.s 0
scoreboard players set @a[tag=vorda_bot] vorda.dance 0
kill @e[type=minecraft:interaction,tag=vorda_knock]
execute if entity @a[name=vordatim] run player vordatim stop
execute if entity @a[name=vordalexa] run player vordalexa stop
execute if entity @a[name=vordamira] run player vordamira stop
execute if entity @a[name=vordakostya] run player vordakostya stop
execute if entity @a[name=vordazhenya] run player vordazhenya stop
