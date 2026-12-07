#!/usr/bin/env bash
# Usage: asm_render.sh OUT_PNG AZIMUTH_DEG ELEVATION_DEG  (renders the build B assembly; credentials never printed)
set -euo pipefail
set -a; . "${ONSHAPE_ENV:-$HOME/dev/onshape/.env}"; set +a
out="$1"; az="$2"; el="$3"
matrix=$(python3 -c "
import math, numpy as np
az, el = math.radians($az), math.radians($el)
d = np.array([math.sin(az) * math.cos(el), -math.cos(az) * math.cos(el), math.sin(el)])  # toward viewer; az 0 = front
r = np.cross([0, 0, 1.0], d); r /= np.linalg.norm(r)
u = np.cross(d, r)
print(','.join(f'{v:.5f}' for row in (r, u, d) for v in (*row, 0.0)))
")
json=$(mktemp)
curl -sS -u "$ONSHAPE_ACCESS_KEY:$ONSHAPE_SECRET" -H 'Accept: application/json' -G \
  "https://cad.onshape.com/api/v10/assemblies/d/776e545ddacb1b3f77986fa4/w/3c7c7fff2a708ae866d283cf/e/1395e92bdca7a3fc47a36321/shadedviews" \
  --data-urlencode "viewMatrix=$matrix" --data-urlencode "outputHeight=900" --data-urlencode "outputWidth=1200" \
  --data-urlencode "pixelSize=0" --data-urlencode "edges=show" -o "$json"
python3 -c "
import json, base64, sys
d = json.load(open('$json'))
if 'images' not in d: sys.exit('no images: ' + str(d)[:300])
open('$out', 'wb').write(base64.b64decode(d['images'][0]))
print('saved $out')
"
rm -f "$json"
