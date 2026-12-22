//! Freemap Outdoor is opt-in. The map can always fall back to the local
//! atlas, and changing the background never mutates the selected data.
use super::*;
use async_lock::Mutex;

mod controls;
mod server;
mod warp;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Target {
    view: View,
    retina: bool,
}

#[derive(Clone)]
pub(super) struct Picture {
    target: Target,
    image: Arc<gpui_kit::RenderImage>,
    credits: String,
}

impl Picture {
    /// Reuse the last frame in its original metric extent while panning.
    /// Never stretch a previous view to fill a new geographic area.
    fn bounds(&self, view: View) -> Option<Frame> {
        let old = self.target.view;
        let extent = old.extent();
        if !(0.5..=2.5).contains(&(view.scale / old.scale)) || !extent.intersects(view.extent()) {
            return None;
        }
        let a = view.screen((extent.min.0, extent.max.1));
        let b = view.screen((extent.max.0, extent.min.1));
        Some(Bounds::new(a, size(b.x - a.x, b.y - a.y)))
    }

    pub fn paint(&self, view: View, w: &mut Window, p: Palette) -> bool {
        let Some(bounds) = self.bounds(view) else {
            return false;
        };
        if w.paint_image(
            view.frame,
            bounds,
            Default::default(),
            self.image.clone(),
            0,
            false,
        )
        .is_err()
        {
            return false;
        }
        let tint = if p.dark { 0.39 } else { 0.10 };
        w.paint_quad(fill(bounds.intersect(&view.frame), p.bg.opacity(tint)));
        true
    }

    pub fn covers(&self, view: View) -> bool {
        self.target.view == view
    }
}

#[derive(Default)]
pub(super) struct Layer {
    store: Arc<Mutex<server::Store>>,
    target: Option<Target>,
    stop: engine::Cancellation,
    pub picture: Option<Picture>,
    pub error: Option<String>,
}

impl Drop for Layer {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

impl Layer {
    fn request(&mut self, target: Target, cx: &mut Cx) {
        if self.target == Some(target) || self.error.is_some() {
            return;
        }
        self.stop.cancel();
        self.target = Some(target);
        if self
            .picture
            .as_ref()
            .is_some_and(|pic| pic.target == target)
        {
            cx.notify();
            return;
        }
        self.stop = engine::Cancellation::default();
        let stop = self.stop.clone();
        let store = self.store.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(220))
                .await;
            if stop.is_cancelled() {
                return;
            }
            let cancel = stop.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let mut store = store.lock().await;
                    ensure!(!cancel.is_cancelled());
                    store.draw(target, &cancel)
                })
                .await;
            let _ = this.update(cx, |a, cx| {
                if stop.is_cancelled() || a.page != Page::Map {
                    return;
                }
                let Base::Freemap(layer) = &mut a.map.base else {
                    return;
                };
                match result {
                    Ok(picture) => layer.picture = Some(picture),
                    Err(error) => {
                        layer.picture = None;
                        layer.error = Some(error.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    // Only the canvas knows the actual available size (including resizes,
    // message bars and switching to the compact layout).
    pub fn on_layout(
        &self,
        camera: Camera,
        cx: &Cx,
    ) -> impl FnOnce(Frame, &mut Window, &mut App) + use<> {
        let this = cx.weak_entity();
        let requested = self.target;
        let failed = self.error.is_some();
        move |bounds, w, cx| {
            let target = Target {
                view: camera.view(bounds),
                retina: w.scale_factor() > 1.25,
            };
            if failed
                || requested == Some(target)
                || bounds.size.width < px(1.)
                || bounds.size.height < px(1.)
            {
                return;
            }
            cx.defer(move |cx| {
                let _ = this.update(cx, |app, cx| {
                    if app.page == Page::Map
                        && app.map.camera.view(app.map.frame.get()) == target.view
                        && let Base::Freemap(layer) = &mut app.map.base
                    {
                        layer.request(target, cx);
                    }
                });
            });
        }
    }
}

impl Base {
    pub fn online(&self) -> Option<&Layer> {
        match self {
            Base::Freemap(layer) => Some(layer),
            _ => None,
        }
    }

    pub fn credit(&self, p: Palette) -> Div {
        let picture = self.online().and_then(|layer| layer.picture.as_ref());
        let osm = Button::new("map-credit")
            .ghost()
            .compact()
            .small()
            .label(if picture.is_some() {
                "© OpenStreetMap contributors"
            } else {
                "© OpenStreetMap contributors · ODbL"
            })
            .tooltip("Informácie o mapovom podklade a licencii")
            .on_click(|_, _, cx| cx.open_url("https://www.openstreetmap.org/copyright"));
        let mut line = row().bg(p.panel.opacity(0.96)).rounded(px(5.));
        if let Some(pic) = picture {
            line = line.child(
                Button::new("map-freemap-credit")
                    .ghost()
                    .compact()
                    .small()
                    .label("© Freemap Slovakia")
                    .tooltip("Freemap Outdoor · podmienky používania")
                    .on_click(|_, _, cx| cx.open_url("https://www.freemap.sk/?tip=exports")),
            );
            if !pic.credits.is_empty() {
                let label = if pic.credits.chars().count() > 21 {
                    "Výškopis".to_owned()
                } else {
                    pic.credits.clone()
                };
                line = line.child(
                    Button::new("map-elevation")
                        .ghost()
                        .compact()
                        .small()
                        .label(label)
                        .tooltip(pic.credits.clone())
                        .on_click(|_, _, cx| cx.open_url(server::LICENSES)),
                );
            }
        }
        line.child(osm)
    }
}
