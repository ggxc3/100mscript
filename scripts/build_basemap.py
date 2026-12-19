#!/usr/bin/env python3
"""Build a standalone offline OSM reference layer. Not part of the app build.

Python 3.12 with osmium 4.4, pyproj 3.8, shapely 2.2. See docs/mapa.md.
Run on the unmodified public Geofabrik Slovakia extract, never on a survey.
"""
import argparse
from collections import Counter, defaultdict
from datetime import datetime
import hashlib
from pathlib import Path
import struct
import zipfile

import osmium
from pyproj import Transformer
from shapely import LineString, Point, Polygon, clip_by_rect, orient_polygons
from shapely.ops import linemerge

# Each tile spans 32768 coordinate units. Quantisation in metres at the
# country, regional and street scales is respectively 16, 2 and 0.25.
LEVELS = [(524288, 110), (65536, 16), (8192, 0.85)]
PARK, LAKE, RIVER, BORDER, STREET, LOCAL, RAIL, ROAD, MAIN, MOTORWAY = range(10)
CITY, TOWN, VILLAGE, SUBURB = range(10, 14)
FIRST = [2, 1, 0, 0, 2, 1, 1, 1, 0, 0, 0, 0, 1, 2]
PLACES = dict(city=CITY, town=TOWN, village=VILLAGE, suburb=SUBURB)
ROADS = dict(motorway=MOTORWAY, trunk=MOTORWAY, primary=MAIN, secondary=ROAD,
             tertiary=LOCAL, residential=STREET, living_street=STREET,
             unclassified=STREET, pedestrian=STREET)
PROJECTION = Transformer.from_pipeline(
    "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad "
    "+step +proj=push +v_3 +step +proj=cart +ellps=WGS84 "
    "+step +inv +proj=helmert +x=485 +y=169.5 +z=483.8 +rx=7.786 +ry=4.398 "
    "+rz=4.103 +s=0 +convention=position_vector "
    "+step +inv +proj=cart +ellps=bessel +step +proj=pop +v_3 "
    "+step +proj=krovak +lat_0=49.5 +lon_0=24.8333333333333 +alpha=30.2881397527778 "
    "+k=0.9999 +x_0=0 +y_0=0 +ellps=bessel"
)


def way_kind(tags, closed):
    road = tags.get('highway', '').removesuffix('_link')
    if road in ROADS and tags.get('area') != 'yes':
        return ROADS[road]
    if tags.get('railway') in ('rail', 'light_rail', 'tram') and 'service' not in tags:
        return RAIL
    if tags.get('waterway') in ('river', 'canal'):
        return RIVER
    if tags.get('admin_level') == '2' and tags.get('boundary') == 'administrative':
        return BORDER
    if closed and (tags.get('natural') == 'water' or tags.get('landuse') == 'reservoir'):
        return LAKE
    if closed and tags.get('leisure') in ('park', 'garden', 'recreation_ground'):
        return PARK
    return None


def project_ring(nodes):
    coords = [(n.lon, n.lat) for n in nodes if n.location.valid()]
    if len(coords) != len(nodes) or len(coords) < 2:
        return []
    return list(zip(*PROJECTION.transform(*zip(*coords))))


def features(source):
    water = osmium.filter.TagFilter(('natural', 'water'), ('waterway', 'riverbank'),
                                   ('landuse', 'reservoir'))
    data = osmium.FileProcessor(str(source)).with_locations('sparse_mem_array')
    data = data.with_areas(water).with_filter(osmium.filter.KeyFilter(
        'highway', 'waterway', 'place', 'railway', 'boundary', 'natural', 'landuse', 'leisure'))
    # Merge short adjoining OSM ways before simplifying long-distance features.
    chains = defaultdict(list)
    for obj in data:
        tags = obj.tags
        if obj.is_area() and not obj.from_way():
            # Rivers such as the Danube are formed by multiple riverbanks,
            # with inner rings representing islands.
            for ring in obj.outer_rings():
                outer = project_ring(ring)
                holes = [project_ring(r) for r in obj.inner_rings(ring)]
                if len(outer) >= 4 and all(len(r) >= 4 for r in holes):
                    poly = Polygon(outer, holes)
                    if poly.area >= 2000 and poly.is_valid:
                        yield LAKE, '', poly
            continue
        if obj.is_node():
            kind = PLACES.get(tags.get('place'))
            if kind is not None and tags.get('name'):
                yield kind, tags['name'], Point(*PROJECTION.transform(obj.location.lon, obj.location.lat))
            continue
        if not obj.is_way():
            continue
        kind = way_kind(tags, obj.is_closed())
        if kind is None or len(obj.nodes) < 2:
            continue
        points = project_ring(obj.nodes)
        if not points:
            continue
        name = tags.get('name', '')
        if kind in (PARK, LAKE):
            if len(points) < 4:
                continue
            poly = Polygon(points)
            if poly.area >= 2000 and poly.is_valid:
                yield kind, '', poly
        elif kind == STREET:
            yield kind, name, LineString(points)
        else:
            if kind == BORDER or kind == RAIL:
                name = ''
            if kind in (LOCAL, ROAD, MAIN, MOTORWAY):
                name = tags.get('ref', name)
            chains[kind, name].append(points)
    for (kind, name), parts in sorted(chains.items()):
        line = linemerge(parts)
        for part in getattr(line, 'geoms', [line]):
            yield kind, name, part


def pieces(shape, size):
    if hasattr(shape, 'geoms'):
        for item in shape.geoms:
            yield from pieces(item, size)
        return
    left, bottom, right, top = shape.bounds
    x0, y0, x1, y1 = [int(x // size) for x in (left, bottom, right, top)]
    if x0 == x1 and y0 == y1:
        yield x0, y0, shape
        return
    for x in range(x0, x1 + 1):
        for y in range(y0, y1 + 1):
            area = clip_by_rect(shape, x * size, y * size, (x + 1) * size, (y + 1) * size)
            for part in getattr(area, 'geoms', [area]):
                if not part.is_empty and part.geom_type == shape.geom_type:
                    yield x, y, part


def encode(kind, name, coords, x, y, size):
    # Unsigned offsets from the SW tile corner, delta-coded modulo 65536.
    packed = bytearray()
    last = (0, 0)
    count = 0
    for east, north in coords:
        xy = (round((east - x * size) * 32768 / size), round((north - y * size) * 32768 / size))
        if xy != last or not count:
            packed.extend(struct.pack('<HH', (xy[0] - last[0]) % 65536, (xy[1] - last[1]) % 65536))
            last = xy
            count += 1
    if count < (4 if kind <= LAKE else 2 if kind < CITY else 1):
        return b''
    label = name.encode('utf-8') if len(name) <= 56 else b''
    return struct.pack('<BBH', kind, len(label), count) + label + packed


def build(source, output):
    tiles = defaultdict(lambda: defaultdict(bytearray))
    counts = Counter()
    for kind, name, geom in features(source):
        counts[kind] += 1
        for level in range(FIRST[kind], len(LEVELS)):
            size, tolerance = LEVELS[level]
            if level < 2 and kind < CITY:
                if geom.length < tolerance * 2 or kind == LAKE and geom.area < 100000:
                    continue
            # Keep only road numbers at regional zoom.
            title = name if level == 2 or kind >= CITY or len(name) <= 6 else ''
            shape = geom.simplify(tolerance, preserve_topology=False) if kind < CITY else geom
            if shape.is_empty:
                continue
            for x, y, part in pieces(shape, size):
                tile = tiles[level, x, y][kind]
                if kind <= LAKE:
                    poly = orient_polygons(part)
                    for ring in [poly.exterior, *poly.interiors]:
                        tile.extend(encode(kind, title, ring.coords, x, y, size))
                else:
                    tile.extend(encode(kind, title, part.coords, x, y, size))
    if not all(counts[k] for k in (CITY, ROAD, STREET, MOTORWAY, RIVER)):
        raise ValueError("Missing OSM data")
    with source.open('rb') as f:
        digest = hashlib.file_digest(f, 'sha256').hexdigest()
    notice = (
        "Slovensko · © OpenStreetMap contributors, ODbL 1.0\n"
        "https://www.openstreetmap.org/copyright\n"
        "https://opendatacommons.org/licenses/odbl/1-0/\n"
        f"Geofabrik · {source.name}\nSHA-256 {digest}\n"
        "Selected and simplified geometries in S-JTSK (EPSG:5514). "
        "This derived database is available under ODbL 1.0.\n"
        "Format and generator: https://github.com/ggxc3/100mscript/blob/main/scripts/build_basemap.py\n"
    )
    with zipfile.ZipFile(output, 'w') as archive:
        def add(key, data):
            info = zipfile.ZipInfo(key, date_time=datetime(1980, 1, 1).timetuple()[:6])
            info.create_system = 3
            archive.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
        add("ODbL.txt", notice.encode('utf-8'))
        for (z, x, y), kinds in sorted(tiles.items()):
            add(f"{z}/{x}/{y}", b''.join(kinds[k] for k in sorted(kinds)))
    print(counts, len(tiles), 'tiles,', output.stat().st_size, 'bytes')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path)
    parser.add_argument('output', type=Path, nargs='?', default=Path('assets/slovensko.zip'))
    args = parser.parse_args()
    build(args.source, args.output)
