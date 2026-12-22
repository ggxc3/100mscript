//! Shared by the offline atlas builder and the desktop decoder.
//! All tiles use the same S-JTSK coordinate axes as the measurements.
macro_rules! kinds {
    ($($kind:ident),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u8)]
        pub enum Kind { $($kind,)* }
        pub const KINDS: &[Kind] = &[$(Kind::$kind,)*];
    };
}

kinds! {
    Park, Lake, River, Border, Street, Local, Rail, Road, Main, Motorway,
    City, Town, Village, Suburb, Field, Meadow, Wood, Urban, Industry, Sport,
    Building, Stream, Service, Footway, Track, District, Landmark, Transit,
    Rock, Wetland, Orchard, Cemetery, Parking, Protected, County, Municipality,
    Bridge, Cycleway, SkiLift, Power, Contour100, Contour50, Contour10,
    HikeRed, HikeBlue, HikeGreen, HikeYellow, Bike, Peak, Saddle, Spring,
    Tower, Halt, Church, Viewpoint, Address, Locality, Tree, Tunnel,
}

pub type TileId = (usize, i32, i32);
// Primary scales 0–2, local detail and fine contour lines.
pub const SIZE: [f64; 5] = [131072., 16384., 4096., 2048., 4096.];
pub const UNITS: [i32; 5] = [8192, 8192, 8192, 8192, 4096];
// Relief samples use the same grid at three resolutions.
pub const RELIEF: i32 = 32768;
pub const CELLS: [usize; 3] = [64, 256, 1024];

// Overview land cover uses the same extent as vector level 0. Each pixel
// stores the type (two high bits) and antialiased coverage (six low bits).
pub const OVERVIEW: usize = SIZE.len() + CELLS.len();
pub const OVERVIEW_SIDE: usize = 512;
pub const LAND: [Kind; 3] = [Kind::Urban, Kind::Wood, Kind::Lake];
pub const ARCHIVES: usize = 9;

// Spread fine detail across smaller independently accessible ZIP directories.
pub fn archive(key: TileId) -> usize {
    let (z, x, _) = key;
    match z {
        0 | 1 | OVERVIEW => 0,
        2 => 1 + x.rem_euclid(2) as usize,
        3 => 3 + x.rem_euclid(3) as usize,
        4 => 6 + x.rem_euclid(2) as usize,
        _ => 8,
    }
}
