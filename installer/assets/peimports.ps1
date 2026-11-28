# Разбор таблицы импорта PE без запуска (аудит безопасности R2-3). Выводит IMPORTS, DELAY и DependentLoadFlags.
# IMAGE_LOAD_CONFIG_DIRECTORY: DependentLoadFlags — смещение 0x4E (64 бит) / 0x3A (32 бит).
param([string]$Path)
$b = [System.IO.File]::ReadAllBytes($Path)
function U16($o){ [BitConverter]::ToUInt16($b,$o) }
function U32($o){ [BitConverter]::ToUInt32($b,$o) }
$pe = U32 0x3C
$coff = $pe + 4
$nsec = U16 ($coff + 2)
$optSize = U16 ($coff + 16)
$opt = $coff + 20
$magic = U16 $opt
$dd = if ($magic -eq 0x20b) { $opt + 112 } else { $opt + 96 }
$secs = @()
$s = $opt + $optSize
for ($i=0; $i -lt $nsec; $i++) {
  $o = $s + 40*$i
  $secs += [pscustomobject]@{ VA = (U32 ($o+12)); VS = (U32 ($o+8)); Raw = (U32 ($o+20)); RS = (U32 ($o+16)) }
}
function Off($rva){ foreach($x in $secs){ if($rva -ge $x.VA -and $rva -lt ($x.VA + [Math]::Max($x.VS,$x.RS))){ return $rva - $x.VA + $x.Raw } }; return -1 }
function Str($o){ $e=$o; while($b[$e] -ne 0){$e++}; [Text.Encoding]::ASCII.GetString($b,$o,$e-$o) }
function DirEnt($idx){ [pscustomobject]@{ RVA = (U32 ($dd + 8*$idx)); Size = (U32 ($dd + 8*$idx + 4)) } }
$imp = DirEnt 1
$names = @()
$o = Off $imp.RVA
while ($o -ge 0) { $nameRva = U32 ($o+12); if ($nameRva -eq 0) { break }; $names += (Str (Off $nameRva)); $o += 20 }
"IMPORTS: " + ($names -join ', ')
$di = DirEnt 13
if ($di.RVA -ne 0) { $o = Off $di.RVA; $d=@(); while($true){ $n = U32 ($o+4); if($n -eq 0){break}; $d += (Str (Off $n)); $o += 32 }; "DELAY: " + ($d -join ', ') } else { "DELAY: none" }
$lc = DirEnt 10
if ($lc.RVA -ne 0) { $o = Off $lc.RVA; $size = U32 $o; if ($magic -eq 0x20b -and $size -ge 0x50) { "DependentLoadFlags: 0x{0:X}" -f (U16 ($o + 0x4E)) } elseif ($magic -ne 0x20b -and $size -ge 0x3C) { "DependentLoadFlags: 0x{0:X}" -f (U16 ($o + 0x3A)) } else { "loadcfg size $size" } } else { "LOADCONFIG: none" }
