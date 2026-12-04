# /function vorda:bot/off — убрать ботов-актёров (вернуть — /function vorda:take или vorda:bot/spawn).
function vorda:take/cancel
execute if entity @a[name=vordatim] run player vordatim kill
execute if entity @a[name=vordalexa] run player vordalexa kill
execute if entity @a[name=vordamira] run player vordamira kill
execute if entity @a[name=vordakostya] run player vordakostya kill
execute if entity @a[name=vordazhenya] run player vordazhenya kill
