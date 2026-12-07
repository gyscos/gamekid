#!/usr/bin/env bash
# Usage: export_stl.sh ELEMENT_ID PART_ID OUT.stl  (build B doc; exports one part as binary STL in mm; credentials never printed)
set -euo pipefail
set -a; . "${ONSHAPE_ENV:-$HOME/dev/onshape/.env}"; set +a
pid=$(python3 -c "import urllib.parse, sys; print(urllib.parse.quote(sys.argv[1], safe=''))" "$2")
curl -sS --location-trusted -u "$ONSHAPE_ACCESS_KEY:$ONSHAPE_SECRET" -H 'Accept: application/octet-stream' \
  "https://cad.onshape.com/api/v10/parts/d/776e545ddacb1b3f77986fa4/w/3c7c7fff2a708ae866d283cf/e/$1/partid/$pid/stl?units=millimeter&mode=binary&grouping=true" \
  -o "$3"
python3 -c "
import struct, sys
d = open(sys.argv[1], 'rb').read()
n = struct.unpack('<I', d[80:84])[0] if len(d) > 84 else 0
if len(d) != 84 + 50 * n: sys.exit('not a binary STL: ' + d[:200].decode(errors='replace'))
print(sys.argv[1], n, 'triangles')
" "$3"
