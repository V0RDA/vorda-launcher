# /function vorda:help — список команд сцены (кликабельно)
tellraw @s {"text":"VORDA Съёмка — команды (щёлкни):","color":"gold","bold":true}
tellraw @s ["",{"text":"[новый дубль]","color":"aqua","clickEvent":{"action":"run_command","value":"/function vorda:reset"},"hoverEvent":{"action":"show_text","contents":"Дверь закрыта, золотой час, все на метках"}},{"text":" /function vorda:reset","color":"gray"}]
tellraw @s ["",{"text":"[убрать метки]","color":"aqua","clickEvent":{"action":"run_command","value":"/function vorda:clear_hints"},"hoverEvent":{"action":"show_text","contents":"Убрать подписи и цветные коврики перед чистовым дублем"}},{"text":" /function vorda:clear_hints","color":"gray"}]
tellraw @s ["",{"text":"[вернуть метки]","color":"aqua","clickEvent":{"action":"run_command","value":"/function vorda:hints"}},{"text":" /function vorda:hints","color":"gray"}]
tellraw @s ["",{"text":"[золотой час]","color":"aqua","clickEvent":{"action":"run_command","value":"/function vorda:golden"}},{"text":" ","color":"gray"},{"text":"[закат]","color":"aqua","clickEvent":{"action":"run_command","value":"/function vorda:sunset"},"hoverEvent":{"action":"show_text","contents":"Солнце у горизонта — для F04"}}]
tellraw @s ["",{"text":"[построить сцену заново]","color":"aqua","clickEvent":{"action":"run_command","value":"/function vorda:scene"}},{"text":" /function vorda:scene","color":"gray"}]
tellraw @s ["",{"text":"Роли: ","color":"gray"},{"text":"/execute as НИК run function vorda:role/friend","color":"white"},{"text":" (или role/host, role/crew)","color":"gray"}]
