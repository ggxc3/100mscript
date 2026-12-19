use super::*;
use measurements::{Cancellation, MapInput, Technology, read_observations, run_with_map};

fn input(path: String) -> MapInput {
    MapInput {
        path,
        ..Default::default()
    }
}

#[test]
fn gps_preview_preserves_order_and_raw_values_without_radio_requirements() {
    let dir = tempdir().unwrap();
    let raw = "device export\r\n\r\nLat;Lng;MCC;MNC;RSRP;UTC\r\n\
        48,1486;17,1077;231;03;-90,5;1789041780\r\n\
        48,1486;17,1077;;;;\r\n\
        ;17,10;231;1;-90;\r\n\
        0;0;;;;\r\n\
        48;181;;;;\r\n\
        NaN;10;;;;\r\n\
        -91;18;;;;\r\n\
        48;Infinity;;;;\r\n";
    let path = put(&dir, "in.csv", raw);
    let observations = read_observations(&input(path.clone()), &Cancellation::default()).unwrap();
    assert_eq!(observations.skipped_gps, 6);
    let points = observations.points;
    assert_eq!(points.len(), 2);
    assert_eq!((points[0].row, points[1].row), (4, 5));
    assert_eq!(
        (points[0].east, points[0].north),
        (points[1].east, points[1].north)
    );
    assert!((points[0].east + 573686.6572317).abs() < 0.00001);
    assert!((points[0].north + 1280322.0973846).abs() < 0.00001);
    assert_eq!(points[0].power, Some(-90.5));
    assert_eq!(points[0].time, Some(1789041780000));
    assert_eq!(points[0].network, Some((231, 3)));
    assert_eq!((points[1].power, points[1].network), (None, None));
    assert_eq!(fs::read_to_string(path).unwrap(), raw);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    let gps = put(&dir, "gps.csv", "GPS log\nLat,Lon\n48,17\n49,18\n");
    let plain = read_observations(&input(gps), &Default::default()).unwrap();
    assert_eq!(plain.points.len(), 2);
    assert_eq!(plain.points[1].row, 4);
}

#[test]
fn map_respects_column_choices_encoding_and_missing_positions() {
    let dir = tempdir().unwrap();
    let text = "Poznámka;X;Y;Longitude;Latitude;TotalPower;SCHPower;ARFCN;Date;Time\n\
        \"Šaľa; mesto\";17,1;48,14;0;0;-70;-85;100;10.9.2026;14:00:12,500\n";
    let mut file = input(put(&dir, "a.csv", encoding_rs::WINDOWS_1250.encode(text).0));
    file.technology = Some(Technology::Gsm);
    file.encoding = Encoding::Windows1250;
    for (key, col) in [("latitude", "Y"), ("longitude", "X"), ("rsrp", "SCHPower")] {
        file.names.insert(key.into(), col.into());
    }
    let observations = read_observations(&file, &Default::default()).unwrap();
    assert_eq!(observations.technology, "GSM");
    assert_eq!(observations.power_column, "SCHPower");
    assert_eq!(observations.frequency_column, "ARFCN");
    let p = observations.points[0];
    assert_eq!(
        (p.latitude, p.longitude, p.frequency, p.power),
        (48.14, 17.1, Some(100.), Some(-85.))
    );
    assert_eq!(
        measurements::local_fields(p.time.unwrap()).unwrap(),
        ["10.09.2026", "14:00:12.500"]
    );
    for bad in ["Y", "absent"] {
        file.names.insert("longitude".into(), bad.into());
        let error = read_observations(&file, &Default::default()).unwrap_err();
        assert!(error.to_string().contains("GPS"));
    }
    let stop = Cancellation::default();
    stop.cancel();
    assert!(
        read_observations(&file, &stop)
            .unwrap_err()
            .to_string()
            .contains("zrušené")
    );
}

#[test]
fn map_scans_all_blocks_including_a_wide_record_and_the_last_fix() {
    let dir = tempdir().unwrap();
    let wide = "x".repeat(1_100_000);
    let path = put(
        &dir,
        "wide.csv",
        format!("{HEADER};Note\n{ROW};first\n{ROW};{wide}\n{ROW};last"),
    );
    let data = read_observations(&input(path), &Default::default()).unwrap();
    assert_eq!(data.points.len(), 3);
    assert_eq!(data.points[2].row, 4);
    assert_eq!(data.points[1].power, Some(-90.));
    assert_eq!(data.points[1].sinr, None);
}

#[test]
fn square_boundary_comes_from_the_cell_not_the_export_marker() {
    let dir = tempdir().unwrap();
    let mut c = config(&dir, &format!("{HEADER}\n{ROW}\n{ROW}"));
    c.zone_mode = "original".into();
    c.zone_size_m = 100.;
    let (_, map) = run_with_map(&c, &|_, _| {}, &Default::default()).unwrap();
    let point = map[0].points[0];
    let raw = read_observations(&input(c.file_path.clone()), &Default::default()).unwrap();
    assert_eq!(raw.points[0].outline(100.), point.outline(100.));
    let [a, b, d, e] = point.outline(c.zone_size_m);
    assert_eq!(b.0 - a.0, 100.);
    assert_eq!(e.1 - a.1, 100.);
    assert_eq!(d, (b.0, e.1));
    assert!(point.east >= a.0 && point.east < d.0 && point.north >= a.1 && point.north < d.1);
    assert_ne!((point.east, point.north), (a.0 + 50., a.1 + 50.));
    assert_eq!(point.detail.pci, Some(10));
    assert_eq!(point.detail.samples, 2);
}

#[test]
fn municipal_definition_culls_by_view_and_includes_unmeasured_cells() {
    use measurements::ReferenceGrid;
    let dir = tempdir().unwrap();
    let path = put(
        &dir,
        "grid.csv",
        "ID,POCET_OBYV,X_UTM,Y_UTM,KOD_OBEC\n41,52,209900,5339200,0111\n42,15,210000,5339200,0222\n43,87,211000,5339200,0111\n",
    );
    let stop = Cancellation::default();
    let all = ReferenceGrid::read(&path, "", &stop).unwrap();
    let west = ReferenceGrid::read(&path, " 0111 ", &stop).unwrap();
    assert_eq!((all.count(), west.count()), (3, 2));
    let points = read_observations(
        &input(put(
            &dir,
            "coords.csv",
            "Latitude;Longitude\n48.14;17.10075\n48.14;17.10095\n",
        )),
        &stop,
    )
    .unwrap()
    .points;
    let cell = west.for_observation(&points[0]).unwrap();
    assert_eq!((cell.id, cell.residents), (41, 52));
    assert_eq!(west.municipality(cell), "0111");
    assert_eq!(all.for_observation(&points[1]).unwrap().id, 42);
    assert!(west.for_observation(&points[1]).is_none());
    let (x, y) = cell.projected();
    assert_eq!(west.at((x, y)).unwrap().id, 41);
    let mut ids = Vec::new();
    west.visit((x - 180., y - 100.), (x + 180., y + 100.), |c| {
        ids.push(c.id)
    });
    assert_eq!(ids, [41]);
    west.visit((x + 900., y - 250.), (x + 1400., y + 250.), |c| {
        ids.push(c.id)
    });
    assert_eq!(ids, [41, 43]);
    let [a, b, c, d] = cell.outline();
    assert!(((a.0 - b.0).hypot(a.1 - b.1) - 100.).abs() < 1.);
    assert!((a.1 - b.1).abs() > 1.);
    assert!(((a.0 + b.0 + c.0 + d.0) / 4. - x).abs() < 0.01);
    assert!(((a.1 + b.1 + c.1 + d.1) / 4. - y).abs() < 0.01);
    assert!(ReferenceGrid::read(&path, "9999", &stop).is_err());
    stop.cancel();
    assert!(ReferenceGrid::read(&path, "", &stop).is_err());
}
