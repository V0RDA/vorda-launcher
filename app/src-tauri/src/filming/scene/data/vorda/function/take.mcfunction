# /function vorda:take — весь ролик 7 одним дублем (~10 с): боты-актёры (мод Carpet) играют по шот-листу,
# камера Nexus снимает планы F01–F04 со склейками точно на удары звука. Начни запись — и запусти.
# Повтор — та же команда (она сама вернёт всё на места). Остановить — /function vorda:take/stop.
execute unless entity @e[type=minecraft:marker,tag=vorda_origin] run return run tellraw @s {"text":"VORDA Съёмка: сцена ещё строится — повтори через пару секунд.","color":"yellow"}
function vorda:take/cancel
function vorda:reset
function vorda:clear_hints
function vorda:bot/legacy
function vorda:bot/spawn
scoreboard players set #wait vorda.s 0
schedule function vorda:take/ready 10t replace
tellraw @a {"text":"VORDA Съёмка: актёры выходят на площадку…","color":"gold"}
