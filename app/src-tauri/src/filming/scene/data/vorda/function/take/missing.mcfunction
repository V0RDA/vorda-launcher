# 15 с прошло, а кого-то из актёров нет: называем, кого именно.
execute unless entity @a[name=vordatim] run tellraw @a {"text":"VORDA Съёмка: нет актёра vordatim.","color":"red"}
execute unless entity @a[name=vordalexa] run tellraw @a {"text":"VORDA Съёмка: нет актёра vordalexa.","color":"red"}
execute unless entity @a[name=vordamira] run tellraw @a {"text":"VORDA Съёмка: нет актёра vordamira.","color":"red"}
execute unless entity @a[name=vordakostya] run tellraw @a {"text":"VORDA Съёмка: нет актёра vordakostya.","color":"red"}
execute unless entity @a[name=vordazhenya] run tellraw @a {"text":"VORDA Съёмка: нет актёра vordazhenya.","color":"red"}
tellraw @a {"text":"VORDA Съёмка: актёры не вышли за 15 с, дубль не начат. Если нет всех — в сборке нет мода Carpet: запусти VORDA-Съёмка.cmd ещё раз. Повтор — /function vorda:take","color":"red"}
