# 15 с прошло, а кого-то из актёров нет: называем, кого именно.
execute unless entity @a[name=VordaTim] run tellraw @a {"text":"VORDA Съёмка: нет актёра VordaTim.","color":"red"}
execute unless entity @a[name=VordaLexa] run tellraw @a {"text":"VORDA Съёмка: нет актёра VordaLexa.","color":"red"}
execute unless entity @a[name=VordaMira] run tellraw @a {"text":"VORDA Съёмка: нет актёра VordaMira.","color":"red"}
execute unless entity @a[name=VordaKostya] run tellraw @a {"text":"VORDA Съёмка: нет актёра VordaKostya.","color":"red"}
execute unless entity @a[name=VordaZhenya] run tellraw @a {"text":"VORDA Съёмка: нет актёра VordaZhenya.","color":"red"}
tellraw @a {"text":"VORDA Съёмка: актёры не вышли за 15 с, дубль не начат. Если нет всех — в сборке нет мода Carpet: запусти VORDA-Съёмка.cmd ещё раз. Повтор — /function vorda:take","color":"red"}
