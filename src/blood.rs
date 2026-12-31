//! Single, synchronous C ABI. Slices stay owned by the caller and every
//! mutable result is disjoint. Rust's generated safe functions enforce both.
include!(concat!(env!("OUT_DIR"), "/blood.rs"));

// MSVC COFF objects emit a reference to this floating-point marker. The
// native MSVC CRT supplies it, the MinGW cross-build uses UCRT directly.
#[cfg(all(target_os = "windows", target_env = "gnu", target_arch = "x86_64"))]
#[unsafe(export_name = "_fltused")]
pub static FLOAT_MARKER: i32 = 0x9875;

/// Stable string IDs allow native and Wasm jobs to lend a whole recording
/// without copying labels into a second runtime or changing CSV spellings.
#[derive(Default)]
pub(crate) struct Strings<'a> {
    ids: std::collections::HashMap<&'a str, u32>,
    names: Vec<&'a str>,
}
impl<'a> Strings<'a> {
    pub fn id(&mut self, s: &'a str) -> u32 {
        if s.is_empty() {
            return 0;
        }
        *self.ids.entry(s).or_insert_with(|| {
            self.names.push(s);
            u32::try_from(self.names.len()).expect("too many radio labels")
        })
    }
    pub fn name(&self, id: u32) -> &'a str {
        self.names[(id - 1) as usize]
    }
    pub fn labels(&self) -> Vec<Label> {
        let mut labels = vec![Label::default(); self.names.len() + 1];
        let mut names = self.names.clone();
        names.sort_unstable_by(|a, b| super::numeric(a, b));
        for (i, s) in names.into_iter().enumerate() {
            labels[self.ids[s] as usize] = Label {
                numeric: super::number(s).unwrap_or(f64::NAN),
                rank: i as u64,
            };
        }
        labels
    }
}

/// Configuration errors are copied into caller storage. No borrowed text,
/// heap pointers or language-specific exceptions cross the ABI.
#[doc(hidden)]
pub fn validate(f: impl FnOnce(&mut [u8]) -> u64) -> anyhow::Result<()> {
    let mut buffer = [0; 512];
    let len = f(&mut buffer) as usize;
    if len != 0 {
        anyhow::bail!("{}", std::str::from_utf8(&buffer[..len])?);
    }
    Ok(())
}

/// Owned state for a batched Blood calculation. It cannot outlive this
/// scope or migrate to another worker, including on cancellation or error.
pub(crate) struct Local {
    token: u64,
    close: fn(u64),
    _thread: std::marker::PhantomData<std::rc::Rc<()>>,
}
impl Local {
    pub fn new(token: u64, close: fn(u64)) -> Self {
        assert_ne!(token, 0);
        Self {
            token,
            close,
            _thread: std::marker::PhantomData,
        }
    }
    pub fn handle(&self) -> u64 {
        self.token
    }
}
impl Drop for Local {
    fn drop(&mut self) {
        (self.close)(self.token);
    }
}
