//! Minimal reader for Unity serialized files (format 22+, little endian data).
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

// 114. i see this number when i close my eyes
pub const MONO_BEHAVIOUR: i32 = 114;
pub const TEXT_ASSET: i32 = 49;
pub const PLAYER_SETTINGS: i32 = 129;
pub const MONO_SCRIPT: i32 = 115;
pub const BUILD_SETTINGS: i32 = 141;
pub const BOX_COLLIDER: i32 = 65;
pub const MESH_COLLIDER: i32 = 64;
pub const RECT_TRANSFORM: i32 = 224;

pub struct Object {
    pub path_id: i64,
    pub offset: u64,
    pub size: u32,
    pub class_id: i32,
    /// Index into `scripts` for MonoBehaviours, -1 otherwise.
    pub script: i16,
}

pub struct SerializedFile {
    file: File,
    /// The whole file, for those that are read from end to end.
    loaded: Option<Vec<u8>>,
    index: HashMap<i64, usize>,
    pub objects: Vec<Object>,
    /// File names referenced by file id 1, 2, 3...
    pub externals: Vec<String>,
    /// (file id, path id) of every script used in this file.
    pub scripts: Vec<(i32, i64)>,
}

// bad file. BAD. sit
fn bad(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

pub struct Cursor<'a> {
    pub data: &'a [u8],
    pub pos: usize,
}

impl<'a> Cursor<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }
    pub fn take(&mut self, n: usize) -> io::Result<&'a [u8]> {
        let end = self.pos.checked_add(n).ok_or_else(|| bad("overflow"))?;
        let out = self.data.get(self.pos..end).ok_or_else(|| bad("unexpected end of data"))?;
        self.pos = end;
        Ok(out)
    }
    pub fn u8(&mut self) -> io::Result<u8> {
        Ok(self.take(1)?[0])
    }
    pub fn i16(&mut self) -> io::Result<i16> {
        Ok(i16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    pub fn i32(&mut self) -> io::Result<i32> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    pub fn i64(&mut self) -> io::Result<i64> {
        Ok(i64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    pub fn f32(&mut self) -> io::Result<f32> {
        Ok(f32::from_bits(self.i32()? as u32))
    }
    /// An object reference: file id and path id.
    pub fn ptr(&mut self) -> io::Result<(i32, i64)> {
        Ok((self.i32()?, self.i64()?))
    }
    pub fn count(&mut self) -> io::Result<usize> {
        usize::try_from(self.i32()?).map_err(|_| bad("negative count"))
    }
    // unity pads to 4 bytes. i pad my commit history
    pub fn align(&mut self) {
        self.pos = (self.pos + 3) & !3;
    }
    pub fn cstr(&mut self) -> io::Result<String> {
        let rest = self.data.get(self.pos..).ok_or_else(|| bad("unexpected end of data"))?;
        let n = rest.iter().position(|&b| b == 0).ok_or_else(|| bad("unterminated string"))?;
        self.pos += n + 1;
        Ok(String::from_utf8_lossy(&rest[..n]).into_owned())
    }
    /// Length prefixed, 4 byte aligned string.
    pub fn string(&mut self) -> io::Result<String> {
        let n = self.count()?;
        let s = String::from_utf8_lossy(self.take(n)?).into_owned();
        self.align();
        Ok(s)
    }
}

/// Reads one type entry and returns its class id and script index.
fn read_type(c: &mut Cursor, trees: bool, is_ref: bool) -> io::Result<(i32, i16)> {
    let class_id = c.i32()?;
    c.u8()?; // stripped
    let script_index = c.i16()?;
    if (is_ref && script_index >= 0) || class_id == MONO_BEHAVIOUR {
        c.take(16)?;
    }
    c.take(16)?;
    if trees {
        let nodes = c.count()?;
        let strings = c.count()?;
        c.take(nodes.checked_mul(32).ok_or_else(|| bad("overflow"))?)?;
        c.take(strings)?;
        if is_ref {
            c.cstr()?;
            c.cstr()?;
            c.cstr()?;
        } else {
            let deps = c.count()?;
            c.take(deps.checked_mul(4).ok_or_else(|| bad("overflow"))?)?;
        }
    }
    Ok((class_id, script_index))
}

impl SerializedFile {
    pub fn open(path: &Path) -> io::Result<Self> {
        let mut file = File::open(path)?;
        let len = file.metadata()?.len();
        let mut h = [0u8; 48];
        file.read_exact(&mut h)?;
        let version = u32::from_be_bytes(h[8..12].try_into().unwrap());
        if !(22..100).contains(&version) {
            return Err(bad("not a supported Unity file"));
        }
        if h[16] != 0 {
            return Err(bad("big endian file"));
        }
        let meta_size = u32::from_be_bytes(h[20..24].try_into().unwrap()) as u64;
        let data_offset = u64::from_be_bytes(h[32..40].try_into().unwrap());
        if meta_size + 48 > len {
            return Err(bad("truncated file"));
        }
        let mut meta = vec![0; meta_size as usize];
        file.read_exact(&mut meta)?;

        // Alignment is relative to the file, and the 48 byte header keeps it unchanged.
        let mut c = Cursor::new(&meta);
        c.cstr()?; // Unity version
        c.i32()?; // platform
        let trees = c.u8()? != 0;
        let n = c.count()?;
        let mut types = Vec::new();
        for _ in 0..n {
            types.push(read_type(&mut c, trees, false)?);
        }
        let n = c.count()?;
        let mut objects = Vec::new();
        for _ in 0..n {
            c.align();
            let path_id = c.i64()?;
            let offset = data_offset + c.i64()? as u64;
            let size = c.i32()? as u32;
            let (class_id, script) = *types.get(c.count()?).ok_or_else(|| bad("bad type index"))?;
            objects.push(Object { path_id, offset, size, class_id, script });
        }
        let n = c.count()?;
        let mut scripts = Vec::new();
        for _ in 0..n {
            let file_id = c.i32()?;
            c.align();
            scripts.push((file_id, c.i64()?));
        }
        let n = c.count()?;
        let mut externals = Vec::new();
        for _ in 0..n {
            c.cstr()?;
            c.take(20)?;
            externals.push(c.cstr()?);
        }
        let index = objects.iter().enumerate().map(|(i, o)| (o.path_id, i)).collect();
        Ok(Self { file, loaded: None, index, objects, externals, scripts })
    }

    pub fn find(&self, path_id: i64) -> Option<&Object> {
        self.index.get(&path_id).map(|i| &self.objects[*i])
    }

    /// Raw bytes of one object.
    pub fn raw(&mut self, path_id: i64) -> io::Result<Vec<u8>> {
        let (offset, size) = self.find(path_id).map(|o| (o.offset, o.size as usize)).ok_or_else(|| bad("missing object"))?;
        self.read(offset, size)
    }

    /// Keeps the file in memory, which makes thousands of small reads fast.
    pub fn load(&mut self) -> io::Result<()> {
        let mut all = Vec::new();
        self.file.seek(SeekFrom::Start(0))?;
        self.file.read_to_end(&mut all)?;
        self.loaded = Some(all);
        Ok(())
    }

    pub fn read(&mut self, offset: u64, size: usize) -> io::Result<Vec<u8>> {
        if let Some(all) = &self.loaded {
            let at = offset as usize;
            return Ok(all.get(at..at + size).ok_or_else(|| bad("unexpected end of data"))?.to_vec());
        }
        self.file.seek(SeekFrom::Start(offset))?;
        let mut out = vec![0; size];
        self.file.read_exact(&mut out)?;
        Ok(out)
    }
}

/// The script reference (file id, path id) of a MonoBehaviour.
pub fn script_ref(data: &[u8]) -> Option<(i32, i64)> {
    let mut c = Cursor::new(data);
    c.take(16).ok()?;
    Some((c.i32().ok()?, c.i64().ok()?))
}
