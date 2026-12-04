# /function vorda:bot/off — убрать ботов-актёров (вернуть — /function vorda:take или vorda:bot/spawn).
function vorda:take/cancel
execute if entity @a[name=VordaTim] run player VordaTim kill
execute if entity @a[name=VordaLexa] run player VordaLexa kill
execute if entity @a[name=VordaMira] run player VordaMira kill
execute if entity @a[name=VordaKostya] run player VordaKostya kill
execute if entity @a[name=VordaZhenya] run player VordaZhenya kill
