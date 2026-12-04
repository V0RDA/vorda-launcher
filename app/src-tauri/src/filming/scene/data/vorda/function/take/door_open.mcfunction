# Запасной путь: если vordalexa не попал по двери — открыть её как обычно (со звуком).
setblock ~2 ~ ~ minecraft:spruce_door[facing=east,half=lower,hinge=left,open=true]
setblock ~2 ~1 ~ minecraft:spruce_door[facing=east,half=upper,hinge=left,open=true]
playsound minecraft:block.wooden_door.open block @a ~2 ~1 ~ 1 1
