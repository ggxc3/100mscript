//! Only fixed Freemap endpoints are contacted. No CSV data, marker, filename,
//! precise GPS coordinate, user token or app configuration is put on the wire.
use super::*;
use image::{ImageFormat, ImageReader, RgbaImage};
use reqwest::blocking::{Client, Response};
use std::collections::BTreeSet;
use std::io::{Cursor, Read};
use warp::{Plan, Tile};

const SERVER: &str = "https://outdoor.tiles.freemap.sk";
pub(super) const LICENSES: &str = "https://outdoor.tiles.freemap.sk/licenses";
const USER_AGENT: &str = concat!("100mscript/", env!("CARGO_PKG_VERSION"));
const MAX_BYTES: u64 = 2 * 1024 * 1024;
const PARALLEL: usize = 3;

#[derive(serde::Deserialize)]
struct License {
    title: String,
}
type Licenses = HashMap<String, Vec<License>>;

fn sources(licenses: &Licenses, header: Option<&str>) -> BTreeSet<String> {
    let mut titles = BTreeSet::new();
    let Some(header) = header else {
        // A missing header doesn't indicate absence of terrain data.
        titles.insert("Výškopis Freemap · zoznam zdrojov".into());
        return titles;
    };
    for code in header
        .split(',')
        .map(str::trim)
        .filter(|c| !c.is_empty() && *c != "o")
    {
        let key = if let Some(region) = code.strip_prefix('s') {
            format!("shading:{region}")
        } else if let Some(region) = code.strip_prefix('c') {
            format!("contours:{region}")
        } else {
            code.to_owned()
        };
        if let Some(entries) = licenses.get(&key) {
            titles.extend(entries.iter().map(|l| l.title.clone()));
        } else {
            titles.insert(format!("Výškopis · {key}"));
        }
    }
    titles
}

struct Outdoor {
    client: Client,
    licenses: Licenses,
}

fn get(client: &Client, url: &str) -> Result<Response> {
    let response = client
        .get(url)
        .send()
        .context("Freemap sa nedá načítať. Skontrolujte pripojenie.")?;
    match response.status().as_u16() {
        200 => Ok(response),
        401 | 403 => bail!("Freemap zamietol prístup k mape."),
        429 => bail!("Freemap obmedzil počet požiadaviek. Skúste to neskôr."),
        _ => bail!("Freemap je dočasne nedostupný."),
    }
}

fn read_limited(reader: impl Read) -> Result<Vec<u8>> {
    let mut bytes = vec![];
    reader
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .context("Spojenie s Freemap sa prerušilo.")?;
    ensure!(
        bytes.len() as u64 <= MAX_BYTES,
        "Príliš veľká odpoveď Freemap."
    );
    Ok(bytes)
}

impl Outdoor {
    fn connect() -> Result<Self> {
        let client = Client::builder()
            .user_agent(USER_AGENT)
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(4))
            .timeout(Duration::from_secs(9))
            .build()
            .context("Nepodarilo sa pripraviť pripojenie k Freemap.")?;
        let data = read_limited(get(&client, LICENSES)?)?;
        let licenses =
            serde_json::from_slice(&data).context("Nečitateľný zoznam zdrojov Freemap.")?;
        Ok(Self { client, licenses })
    }
}

fn decode(data: &[u8]) -> Result<RgbaImage> {
    let mut reader = ImageReader::new(Cursor::new(data)).with_guessed_format()?;
    ensure!(matches!(
        reader.format(),
        Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)
    ));
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(512);
    limits.max_image_height = Some(512);
    limits.max_alloc = Some(8 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode()?;
    ensure!(matches!(image.width(), 256 | 512) && image.width() == image.height());
    Ok(image.into_rgba8())
}

struct Download {
    pixels: Arc<RgbaImage>,
    sources: BTreeSet<String>,
}

trait TileSource: Send + Sync {
    fn fetch(&self, tile: Tile) -> Result<Download>;
}

impl TileSource for Outdoor {
    fn fetch(&self, tile: Tile) -> Result<Download> {
        let response = get(&self.client, &format!("{SERVER}/{}", tile.path()))?;
        let header = response
            .headers()
            .get("X-Attribution")
            .and_then(|h| h.to_str().ok());
        let sources = sources(&self.licenses, header);
        let pixels = decode(&read_limited(response)?).context("Freemap neposlal platnú mapu.")?;
        Ok(Download {
            pixels: Arc::new(pixels),
            sources,
        })
    }
}

#[derive(Default)]
pub(super) struct Store {
    source: Option<Box<dyn TileSource>>,
    // Keep only the visible tiles for overlapping pans. Never prefetch or
    // write them to disk. A map session owns its client and its tile memory.
    visible: HashMap<Tile, Download>,
}

impl Store {
    fn load(&mut self, plan: &Plan, stop: &engine::Cancellation) -> Result<()> {
        let wanted = plan.tiles().collect::<HashSet<_>>();
        self.visible.retain(|key, _| wanted.contains(key));
        let missing: Vec<_> = wanted
            .into_iter()
            .filter(|t| !self.visible.contains_key(t))
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        ensure!(!stop.is_cancelled());
        let started = Instant::now();
        if self.source.is_none() {
            self.source = Some(Box::new(Outdoor::connect()?));
        }
        let source = self.source.as_deref().unwrap();
        // Update the visible set in small batches. A changed viewport or
        // rejected request prevents the rest of the batch queue from starting.
        for batch in missing.chunks(PARALLEL) {
            ensure!(!stop.is_cancelled());
            ensure!(
                started.elapsed() < Duration::from_secs(15),
                "Freemap odpovedá príliš pomaly. Skúste to neskôr."
            );
            std::thread::scope(|scope| -> Result<()> {
                let mut tasks = vec![];
                for &tile in batch {
                    let handle = std::thread::Builder::new()
                        .spawn_scoped(scope, move || {
                            ensure!(!stop.is_cancelled());
                            source.fetch(tile)
                        })
                        .context("Nedá sa spustiť načítanie mapy.")?;
                    tasks.push((tile, handle));
                }
                for (tile, task) in tasks {
                    let image = task
                        .join()
                        .map_err(|_| anyhow::anyhow!("Chyba pri čítaní mapy."))??;
                    self.visible.insert(tile, image);
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    pub fn draw(&mut self, target: Target, stop: &engine::Cancellation) -> Result<Picture> {
        let plan =
            Plan::new(target, stop).context("Oblasť je mimo rozsahu Freemap. Priblížte mapu.")?;
        self.load(&plan, stop)?;
        let images = self
            .visible
            .iter()
            .map(|(&tile, data)| (tile, data.pixels.clone()))
            .collect();
        let pixels = plan
            .render(&images, stop)
            .context("Chyba pri vykreslení Freemap.")?;
        let credits: BTreeSet<_> = self
            .visible
            .values()
            .flat_map(|d| d.sources.iter().cloned())
            .collect();
        Ok(Picture {
            target,
            image: Arc::new(gpui_kit::RenderImage::new([image::Frame::new(pixels)])),
            credits: credits.into_iter().collect::<Vec<_>>().join(" · "),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    struct TestTiles {
        requests: Arc<AtomicUsize>,
        fail: bool,
    }

    impl TileSource for TestTiles {
        fn fetch(&self, tile: Tile) -> Result<Download> {
            self.requests.fetch_add(1, Ordering::SeqCst);
            ensure!(!self.fail, "Skúšobný výpadok Freemap.");
            assert!(tile.z <= 18);
            Ok(Download {
                pixels: Arc::new(RgbaImage::from_pixel(
                    256,
                    256,
                    image::Rgba([15, 91, 201, 255]),
                )),
                sources: BTreeSet::from(["DMR 5.0 · ÚGKK SR".into()]),
            })
        }
    }

    fn fixture(fail: bool) -> (Store, Arc<AtomicUsize>) {
        let requests = Arc::new(AtomicUsize::new(0));
        let source = Some(Box::new(TestTiles {
            requests: requests.clone(),
            fail,
        }) as Box<dyn TileSource>);
        (
            Store {
                source,
                visible: HashMap::new(),
            },
            requests,
        )
    }

    #[cfg(feature = "ui-tests")]
    impl Desktop {
        pub(in crate::desktop) fn freemap_test_source(&self, fail: bool) -> Arc<AtomicUsize> {
            let layer = self.map.base.online().unwrap();
            let (store, requests) = fixture(fail);
            *layer.store.try_lock().unwrap() = store;
            requests
        }
    }

    #[test]
    fn only_visible_tiles_are_held_and_pixels_use_gpui_channel_order() {
        let (mut store, requests) = fixture(false);
        let frame = Bounds::new(point(px(0.), px(0.)), size(px(358.), px(279.)));
        let mut target = Target {
            view: Camera::default().view(frame),
            retina: false,
        };
        target.view.scale = 1.;
        let stop = engine::Cancellation::default();
        let image = store.draw(target, &stop).unwrap();
        let count = requests.load(Ordering::SeqCst);
        assert!(count > 0);
        assert!(
            image
                .image
                .as_bytes(0)
                .unwrap()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| *p == [201, 91, 15, 255])
        );
        store.draw(target, &stop).unwrap();
        assert_eq!(requests.load(Ordering::SeqCst), count);
        target.view.center.0 += 12000.;
        store.draw(target, &stop).unwrap();
        assert_eq!(requests.load(Ordering::SeqCst), count + store.visible.len());
        stop.cancel();
        assert!(store.draw(target, &stop).is_err());
    }

    #[test]
    fn an_outage_stops_remaining_requests_and_does_not_create_a_picture() {
        let (mut store, requests) = fixture(true);
        let frame = Bounds::new(point(px(0.), px(0.)), size(px(900.), px(700.)));
        let target = Target {
            view: Camera::default().view(frame),
            retina: true,
        };
        assert!(store.draw(target, &Default::default()).is_err());
        assert!((1..=PARALLEL).contains(&requests.load(Ordering::SeqCst)));
        assert!(store.visible.is_empty());
    }

    #[test]
    fn source_credit_combines_shading_and_contours_without_duplicates() {
        let dict: Licenses = serde_json::from_str(
            r#"{
            "contours:sk":[{"title":"ÚGKK SR"}],
            "shading:sk":[{"title":"ÚGKK SR"}],
            "shading:_":[{"title":"GEDTM30"}]
        }"#,
        )
        .unwrap();
        let names = sources(&dict, Some("csk,o,ssk,s_"));
        assert_eq!(names, BTreeSet::from(["ÚGKK SR".into(), "GEDTM30".into()]));
        assert!(sources(&dict, Some("o")).is_empty());
        assert!(!sources(&dict, None).is_empty());
        assert!(USER_AGENT.starts_with("100mscript/"));
    }

    #[test]
    fn invalid_or_oversized_images_are_rejected_before_rendering() {
        let encode = |side, format| {
            let mut data = Cursor::new(Vec::new());
            RgbaImage::new(side, side)
                .write_to(&mut data, format)
                .unwrap();
            data.into_inner()
        };
        assert!(decode(b"<!doctype html>").is_err());
        assert!(read_limited(std::io::repeat(0)).is_err());
        assert!(decode(&encode(513, ImageFormat::Png)).is_err());
        assert!(decode(&encode(64, ImageFormat::Png)).is_err());
        assert!(decode(&encode(256, ImageFormat::Png)).is_ok());
        assert!(decode(&encode(512, ImageFormat::WebP)).is_ok());
    }
}
