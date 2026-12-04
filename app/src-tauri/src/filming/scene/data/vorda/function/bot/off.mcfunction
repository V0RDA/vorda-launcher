# /function vorda:bot/off — убрать ботов-актёров (вернуть — /function vorda:take или vorda:bot/spawn).
function vorda:take/cancel
execute if entity @a[name=Tim] run player Tim kill
execute if entity @a[name=Lexa] run player Lexa kill
execute if entity @a[name=Mira] run player Mira kill
execute if entity @a[name=Kostya] run player Kostya kill
execute if entity @a[name=Zhenya] run player Zhenya kill
