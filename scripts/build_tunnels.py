#!/usr/bin/env python3
"""Build the clickable road and rail tunnel overlay for Freemap Slovakia.

Python 3.12 with osmium 4.4, pyproj 3.8, shapely 2.2. See docs/mapa.md.
Run on the unmodified public Geofabrik Slovakia extract, never on a survey.
"""
import argparse
from collections import defaultdict
import hashlib
import json
from pathlib import Path

import osmium
from pyproj import Transformer
from shapely.ops import linemerge

PROJECTION = Transformer.from_pipeline(
    "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad "
    "+step +proj=push +v_3 +step +proj=cart +ellps=WGS84 "
    "+step +inv +proj=helmert +x=485 +y=169.5 +z=483.8 +rx=7.786 +ry=4.398 "
    "+rz=4.103 +s=0 +convention=position_vector "
    "+step +inv +proj=cart +ellps=bessel +step +proj=pop +v_3 "
    "+step +proj=krovak +lat_0=49.5 +lon_0=24.8333333333333 +alpha=30.2881397527778 "
    "+k=0.9999 +x_0=0 +y_0=0 +ellps=bessel"
)


def project_ring(nodes):
    coords = [(n.lon, n.lat) for n in nodes if n.location.valid()]
    if len(coords) != len(nodes) or len(coords) < 2:
        return []
    return list(zip(*PROJECTION.transform(*zip(*coords))))


def build_tunnels(source, output):
    """Keep whole centre lines, independent of tile or zoom boundaries."""
    roads = {'motorway', 'trunk', 'primary', 'secondary', 'tertiary',
             'residential', 'unclassified', 'living_street'}
    lines = defaultdict(list)
    ways = osmium.FileProcessor(str(source)).with_locations('sparse_mem_array')
    for way in ways.with_filter(osmium.filter.KeyFilter('tunnel')):
        if not way.is_way() or way.tags.get('tunnel') != 'yes':
            continue
        tags = way.tags
        rail = tags.get('railway') in ('rail', 'light_rail', 'tram')
        if not rail and tags.get('highway', '').removesuffix('_link') not in roads:
            continue
        title = tags.get('tunnel:name') or tags.get('name') or tags.get('ref') or ''
        if 'tunel' not in title.lower():
            kind = 'Železničný tunel' if rail else 'Cestný tunel'
            title = f'{kind} · {title}' if title else kind
        coords = project_ring(way.nodes)
        if coords:
            lines[rail, title].append(coords)
    tunnels = []
    for (_, name), parts in sorted(lines.items()):
        merged = linemerge(parts)
        for line in getattr(merged, 'geoms', [merged]):
            if line.is_empty or line.is_ring:
                continue
            path = [(round(x, 2), round(y, 2)) for x, y in line.coords]
            tunnels.append(dict(name=name, path=path))
    if not tunnels:
        raise ValueError('Missing tunnel data')
    with source.open('rb') as f:
        digest = hashlib.file_digest(f, 'sha256').hexdigest()
    result = dict(credit='© OpenStreetMap contributors · https://www.openstreetmap.org/copyright',
                  license='ODbL 1.0 · https://opendatacommons.org/licenses/odbl/1-0/',
                  source=f'Geofabrik · {source.name}', sha256=digest, crs='EPSG:5514',
                  tunnels=tunnels)
    output.write_text(json.dumps(result, ensure_ascii=False, separators=(',', ':')) + '\n',
                      encoding='utf-8')
    print(len(tunnels), 'tunnel lines in', output)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path)
    parser.add_argument('output', type=Path, nargs='?', default=Path('assets/tunely.json'))
    args = parser.parse_args()
    build_tunnels(args.source, args.output)
