#!/usr/bin/env python3
"""Build a standalone offline OSM reference layer. Not part of the app build.

Python 3.12 with osmium 4.4, pyproj 3.8, shapely 2.2. See docs/mapa.md.
Run on the unmodified public Geofabrik Slovakia extract, never on a survey.
"""
import argparse
from collections import Counter, defaultdict
from datetime import datetime
import hashlib
import json
from pathlib import Path
import struct
import zipfile

import osmium
from pyproj import Transformer
from shapely import LineString, Point, Polygon, clip_by_rect, orient_polygons
from shapely.ops import linemerge

# Levels 0–2 are complete maps. Level 3 only adds local detail to level 2.
# Its smaller tiles bound decoding work when zooming into a dense town.
LEVELS = [(524288, 120), (65536, 16), (8192, 1.1), (2048, 0.45)]
PARK, LAKE, RIVER, BORDER, STREET, LOCAL, RAIL, ROAD, MAIN, MOTORWAY = range(10)
CITY, TOWN, VILLAGE, SUBURB = range(10, 14)
FIELD, MEADOW, WOOD, URBAN, INDUSTRY, SPORT, BUILDING = range(14, 21)
STREAM, SERVICE, FOOTWAY, TRACK, DISTRICT, LANDMARK, TRANSIT = range(21, 28)
AREAS = {PARK, LAKE, FIELD, MEADOW, WOOD, URBAN, INDUSTRY, SPORT, BUILDING}
LABELS = {CITY, TOWN, VILLAGE, SUBURB, DISTRICT, LANDMARK, TRANSIT}
OVERLAY = {BUILDING, SERVICE, FOOTWAY, LANDMARK, TRANSIT}
FIRST = [2, 1, 0, 0, 2, 1, 1, 1, 0, 0, 0, 0, 1, 2,
         2, 2, 0, 1, 1, 2, 3, 2, 3, 3, 2, 2, 3, 3]
PLACES = dict(city=CITY, town=TOWN, village=VILLAGE, suburb=SUBURB,
              neighbourhood=DISTRICT, hamlet=DISTRICT, quarter=DISTRICT)
ROADS = dict(motorway=MOTORWAY, trunk=MOTORWAY, primary=MAIN, secondary=ROAD,
             tertiary=LOCAL, residential=STREET, living_street=STREET,
             unclassified=STREET, pedestrian=STREET, service=SERVICE,
             cycleway=FOOTWAY, footway=FOOTWAY, steps=FOOTWAY, path=FOOTWAY, track=TRACK)
# Closed ways and multipolygon relations use the same classification.
LAND = {
    'natural': dict(water=LAKE, wood=WOOD, scrub=MEADOW, grassland=MEADOW, wetland=MEADOW),
    'landuse': dict(reservoir=LAKE, basin=LAKE, forest=WOOD, meadow=MEADOW, grass=MEADOW,
                    village_green=PARK, cemetery=PARK, vineyard=MEADOW, orchard=MEADOW,
                    farmland=FIELD, farmyard=URBAN, residential=URBAN, industrial=INDUSTRY,
                    commercial=INDUSTRY, retail=INDUSTRY, allotments=PARK),
    'waterway': dict(riverbank=LAKE),
    'leisure': dict(park=PARK, garden=PARK, recreation_ground=PARK, pitch=SPORT,
                    stadium=SPORT, sports_centre=SPORT, playground=SPORT),
}
PROJECTION = Transformer.from_pipeline(
    "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad "
    "+step +proj=push +v_3 +step +proj=cart +ellps=WGS84 "
    "+step +inv +proj=helmert +x=485 +y=169.5 +z=483.8 +rx=7.786 +ry=4.398 "
    "+rz=4.103 +s=0 +convention=position_vector "
    "+step +inv +proj=cart +ellps=bessel +step +proj=pop +v_3 "
    "+step +proj=krovak +lat_0=49.5 +lon_0=24.8333333333333 +alpha=30.2881397527778 "
    "+k=0.9999 +x_0=0 +y_0=0 +ellps=bessel"
)


def landmark(tags):
    if (tags.get('railway') in ('station', 'halt', 'tram_stop')
            or tags.get('highway') == 'bus_stop' or tags.get('amenity') == 'bus_station'):
        return TRANSIT
    if (tags.get('amenity') in ('school', 'hospital', 'university', 'place_of_worship',
                              'townhall', 'library', 'theatre', 'post_office', 'fire_station')
            or tags.get('historic') in ('castle', 'monument', 'ruins')
            or tags.get('tourism') in ('museum', 'attraction', 'viewpoint')
            or tags.get('natural') == 'peak' or tags.get('leisure') == 'stadium'):
        return LANDMARK
    return None


def way_kind(tags, closed):
    if closed and tags.get('building', 'no') not in ('no', 'construction', 'ruins'):
        return BUILDING
    road = tags.get('highway', '').removesuffix('_link')
    if road in ROADS and tags.get('area') != 'yes':
        return ROADS[road]
    if tags.get('railway') in ('rail', 'light_rail', 'tram') and 'service' not in tags:
        return RAIL
    if tags.get('waterway') in ('river', 'canal'):
        return RIVER
    if tags.get('waterway') == 'stream':
        return STREAM
    if tags.get('admin_level') == '2' and tags.get('boundary') == 'administrative':
        return BORDER
    if closed:
        for key, values in LAND.items():
            kind = values.get(tags.get(key))
            if kind is not None:
                return kind
    return None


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


def features(source):
    areas = osmium.filter.TagFilter(*((k, v) for k, tags in LAND.items() for v in tags),
                                    ('building', 'yes'))
    data = osmium.FileProcessor(str(source)).with_locations('sparse_mem_array')
    data = data.with_areas(areas).with_filter(osmium.filter.KeyFilter(
        'highway', 'waterway', 'place', 'railway', 'boundary', 'natural', 'landuse', 'leisure',
        'building', 'amenity', 'historic', 'tourism'))
    # Merge short adjoining OSM ways before simplifying long-distance features.
    chains = defaultdict(list)
    for obj in data:
        tags = obj.tags
        if obj.is_area():
            if obj.from_way():
                continue
            kind = way_kind(tags, True)
            if kind not in AREAS:
                continue
            for ring in obj.outer_rings():
                outer = project_ring(ring)
                holes = [project_ring(r) for r in obj.inner_rings(ring)]
                if len(outer) >= 4 and all(len(r) >= 4 for r in holes):
                    poly = Polygon(outer, holes)
                    if poly.area >= 25 and poly.is_valid:
                        yield kind, '', poly
            continue
        if obj.is_node():
            name = tags.get('name')
            if name and obj.location.valid():
                kind = PLACES.get(tags.get('place'))
                if kind is None:
                    kind = landmark(tags)
                if kind is not None:
                    yield kind, name, Point(*PROJECTION.transform(obj.location.lon, obj.location.lat))
            continue
        if not obj.is_way() or len(obj.nodes) < 2:
            continue
        kind = way_kind(tags, obj.is_closed())
        name = tags.get('name', '')
        marker = landmark(tags) if name and obj.is_closed() else None
        if kind is None and marker is None:
            continue
        points = project_ring(obj.nodes)
        if not points:
            continue
        if kind in AREAS or marker is not None:
            if len(points) < 4:
                continue
            poly = Polygon(points)
            if not poly.is_valid:
                continue
            if marker is not None:
                yield marker, name, poly.representative_point()
            if kind in AREAS and poly.area >= (15 if kind == BUILDING else 60):
                yield kind, '', poly
        elif kind in (STREET, SERVICE, TRACK, FOOTWAY, STREAM):
            yield kind, name if kind in (STREET, STREAM) else '', LineString(points)
        elif kind is not None:
            if kind in (BORDER, RAIL):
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
    # The origin of each feature is absolute. Signed variable-length
    # differences keep short building edges and adjacent path nodes small.
    units = min(32768, 4 * size)
    points = []
    for east, north in coords:
        xy = (round((east - x * size) * units / size), round((north - y * size) * units / size))
        if not points or xy != points[-1]:
            points.append(xy)
    if kind in AREAS and points and points[-1] == points[0]:
        points.pop()
    if len(points) < (3 if kind in AREAS else 1 if kind in LABELS else 2):
        return b''
    label = name.encode('utf-8') if len(name) <= 56 else b''
    packed = bytearray(struct.pack('<BBH', kind, len(label), len(points)))
    packed.extend(label)
    last = points[0]
    packed.extend(struct.pack('<HH', *last))
    for xy in points[1:]:
        for d in (xy[0] - last[0], xy[1] - last[1]):
            z = 2 * d if d >= 0 else -2 * d - 1
            while z >= 128:
                packed.append(128 | (z & 127))
                z >>= 7
            packed.append(z)
        last = xy
    return packed


def build(source, output):
    tiles = defaultdict(lambda: defaultdict(bytearray))
    counts = Counter()
    for seq, (kind, name, geom) in enumerate(features(source)):
        counts[kind] += 1
        if seq and seq % 500000 == 0:
            print(seq, 'features,', len(tiles), 'tiles')
        for level in range(FIRST[kind], 4 if kind in OVERLAY else 3):
            size, tolerance = LEVELS[level]
            if level < 2 and kind not in LABELS:
                if geom.length < tolerance * 2 or (kind in AREAS and geom.area < (400000 if level == 0 else 25000)):
                    continue
            title = name if level == 2 or kind in LABELS or len(name) <= 6 else ''
            # Do not spend building-level precision on forest boundaries
            # or winding field tracks when fitting a town on screen.
            if level == 2:
                if kind in (WOOD, FIELD, MEADOW):
                    tolerance = 3.5
                elif kind in (TRACK, STREAM):
                    tolerance = 2.5
            shape = geom if kind in LABELS else geom.simplify(tolerance, preserve_topology=False)
            if shape.is_empty:
                continue
            for x, y, part in pieces(shape, size):
                tile = tiles[level, x, y][kind]
                if kind in AREAS:
                    poly = orient_polygons(part)
                    for ring in [poly.exterior, *poly.interiors]:
                        tile.extend(encode(kind, title, ring.coords, x, y, size))
                else:
                    tile.extend(encode(kind, title, part.coords, x, y, size))
    if not all(counts[k] for k in (CITY, ROAD, STREET, MOTORWAY, RIVER, WOOD, BUILDING)):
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
    detail = output.with_name(output.stem + '-detail.zip')
    write_tiles(output, tiles, notice, detail=False)
    write_tiles(detail, tiles, notice, detail=True)
    print(counts, len(tiles), 'tiles,', output.stat().st_size, '+', detail.stat().st_size, 'bytes')


def write_tiles(output, tiles, notice, detail):
    with zipfile.ZipFile(output, 'w') as archive:
        def add(key, data):
            info = zipfile.ZipInfo(key, date_time=datetime(1980, 1, 1).timetuple()[:6])
            info.create_system = 3
            archive.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
        add("ODbL.txt", notice.encode('utf-8'))
        for (z, x, y), kinds in sorted(tiles.items()):
            if (z == 3) == detail:
                add(f"{z}/{x}/{y}", b''.join(kinds[k] for k in sorted(kinds)))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path)
    parser.add_argument('output', type=Path, nargs='?', default=Path('assets/slovensko.zip'))
    parser.add_argument('--tunnels-only', action='store_true', help='Only regenerate tunely.json')
    args = parser.parse_args()
    if not args.tunnels_only:
        build(args.source, args.output)
    build_tunnels(args.source, args.output.with_name('tunely.json'))
