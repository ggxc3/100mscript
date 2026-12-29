// WASI preview 1, scoped to one calculation worker. Inputs are immutable File
// handles. Read windows avoid loading a multi-GB recording into JS or wasm.
// Scratch files have independent open positions, stable inodes and sparse pages.
const utf8 = new TextEncoder()
const decode = new TextDecoder()
const block = 256 * 1024
const badFd = 8,
  exists = 20,
  invalid = 28,
  isDir = 31,
  missing = 44,
  notDir = 54,
  denied = 76
const directory = 3,
  regular = 4,
  char = 2
const bottom = (1n << 30n) - 1n
function clean(name) {
  const segments = name.split('/').filter((s) => s && s !== '.')
  if (segments.some((s) => s === '..' || s.includes('\0'))) return null
  return segments.join('/')
}

class Entry {
  chunks = []
  modified = BigInt(Date.now()) * 1_000_000n
  constructor(id, type, file) {
    this.id = BigInt(id)
    this.type = type
    this.file = file
    this.size = file?.size ?? file?.byteLength ?? 0
    // User files have a stable snapshot timestamp. Bundled filters are
    // immutable byte arrays, so remounting must not change their version.
    if (file) this.modified = BigInt(file.lastModified ?? 0) * 1_000_000n
  }
  read(at, view) {
    const n = Math.min(view.length, Math.max(0, this.size - at))
    if (this.file instanceof Uint8Array) {
      view.set(this.file.subarray(at, at + n))
      return n
    }
    for (let i = 0; i < n;) {
      const index = Math.floor(at / block),
        offset = at % block
      const len = Math.min(block - offset, n - i)
      let src = this.chunks[index]
      if (this.file) {
        if (this.cached !== index) {
          this.cache = new Uint8Array(
            new FileReaderSync().readAsArrayBuffer(this.file.slice(index * block, (index + 1) * block)),
          )
          this.cached = index
        }
        src = this.cache
        if (src.length < offset + len) throw new Error('Záznam sa počas čítania zmenil.')
      }
      if (src) view.set(src.subarray(offset, offset + len), i)
      else view.fill(0, i, i + len)
      i += len
      at += len
    }
    return n
  }
  write(at, view) {
    for (let i = 0; i < view.length;) {
      const index = Math.floor(at / block),
        offset = at % block
      const len = Math.min(block - offset, view.length - i)
      const part = (this.chunks[index] ??= new Uint8Array(block))
      part.set(view.subarray(i, i + len), offset)
      i += len
      at += len
    }
    this.size = Math.max(at, this.size)
  }
  blob() {
    return new Blob(this.chunks.map((part, i) => part.subarray(0, this.size - i * block)))
  }
}

export function localFiles(stderr = () => {}) {
  let memory,
    serial = 0,
    descriptor = 5
  const files = new Map(),
    handles = new Map()
  const entry = (type, file) => new Entry(++serial, type, file)
  const open = (fd, inode, name = '') => handles.set(fd, { inode, name, at: 0 })
  const mount = (name, file) => {
    name = clean(name)
    if (!name) throw new Error('Neplatný názov vstupu.')
    const parts = name.split('/')
    for (let i = 1; i < parts.length; i++) {
      const path = parts.slice(0, i).join('/')
      if (!files.has(path)) files.set(path, entry(directory))
    }
    files.set(name, entry(regular, file))
  }
  const bytes = (p, n) => new Uint8Array(memory.buffer, p >>> 0, n >>> 0)
  const data = () => new DataView(memory.buffer)
  const put32 = (p, n) => data().setUint32(p, n, true)
  const put64 = (p, n) => data().setBigUint64(p, BigInt(n), true)
  const root = entry(directory)
  for (const dir of ['', 'tmp', 'in', 'out', 'maps', 'filters', 'filtre_5G']) {
    files.set(dir, dir ? entry(directory) : root)
  }
  for (const fd of [0, 1, 2]) open(fd, entry(char))
  open(3, root)
  open(4, root)
  const preopens = new Map([
    [3, '.'],
    [4, '/'],
  ])
  function path(fd, p, n) {
    const file = handles.get(fd)
    if (!file || file.inode.type !== directory) return null
    return clean(file.name + '/' + decode.decode(bytes(p, n)))
  }
  function stat(inode, p) {
    if (!inode) return missing
    bytes(p, 64).fill(0)
    put64(p, 1)
    put64(p + 8, inode.id)
    data().setUint8(p + 16, inode.type)
    put64(p + 24, 1)
    put64(p + 32, inode.size)
    for (const k of [40, 48, 56]) put64(p + k, inode.modified)
    return 0
  }
  function io(fd, iov, len, result, writing) {
    const h = handles.get(fd)
    if (!h) return badFd
    if (h.inode.type === directory) return isDir
    if (writing && h.inode.file) return denied
    let amount = 0
    for (let i = 0; i < len; i++, iov += 8) {
      const view = bytes(data().getUint32(iov, true), data().getUint32(iov + 4, true))
      let size = view.byteLength
      if (fd < 3) {
        if (writing) stderr(decode.decode(view))
        else size = 0
      } else if (writing) h.inode.write(h.at, view)
      else size = h.inode.read(h.at, view)
      amount += size
      h.at += size
      if (size < view.byteLength) break
    }
    put32(result, amount)
    return 0
  }
  function move(src, dest, link) {
    const file = files.get(src)
    if (!file) return missing
    if (!dest || file.file || file.type !== regular || files.get(dest)?.file) return denied
    if (link && files.has(dest)) return exists
    if (!link) files.delete(src)
    files.set(dest, file)
    return 0
  }
  const empty = (a, b) => {
    put32(a, 0)
    put32(b, 0)
    return 0
  }
  const wasi = {
    args_sizes_get: empty,
    environ_sizes_get: empty,
    environ_get: () => 0,
    args_get: () => 0,
    sched_yield: () => 0,
    proc_exit(status) {
      throw new Error('Výpočet bol ukončený (' + status + ').')
    },
    random_get(ptr, len) {
      for (let i = 0; i < len; i += 65536) {
        crypto.getRandomValues(bytes(ptr + i, Math.min(65536, len - i)))
      }
      return 0
    },
    clock_time_get(clock, _precision, ptr) {
      put64(ptr, clock === 0 ? BigInt(Date.now()) * 1_000_000n : BigInt(Math.floor(performance.now() * 1e6)))
      return 0
    },
    fd_prestat_get(fd, p) {
      if (!preopens.has(fd)) return badFd
      put32(p, 0)
      put32(p + 4, 1)
      return 0
    },
    fd_prestat_dir_name(fd, p, n) {
      if (!preopens.has(fd) || n < 1) return badFd
      bytes(p, 1).set(utf8.encode(preopens.get(fd)))
      return 0
    },
    fd_fdstat_get(fd, p) {
      const h = handles.get(fd)
      if (!h) return badFd
      bytes(p, 24).fill(0)
      data().setUint8(p, h.inode.type)
      put64(p + 8, bottom)
      put64(p + 16, bottom)
      return 0
    },
    fd_filestat_get(fd, p) {
      return stat(handles.get(fd)?.inode, p)
    },
    path_filestat_get(fd, _flags, p, n, out) {
      return stat(files.get(path(fd, p, n)), out)
    },
    fd_close(fd) {
      return handles.delete(fd) ? 0 : badFd
    },
    fd_read(...args) {
      return io(...args, false)
    },
    fd_write(...args) {
      return io(...args, true)
    },
    fd_sync: () => 0,
    fd_datasync: () => 0,
    fd_seek(fd, offset, whence, result) {
      const h = handles.get(fd)
      if (!h) return badFd
      const at = Number(offset) + [0, h.at, h.inode.size][whence]
      if (!Number.isSafeInteger(at) || at < 0) return invalid
      h.at = at
      put64(result, at)
      return 0
    },
    fd_tell(fd, result) {
      return wasi.fd_seek(fd, 0n, 1, result)
    },
    fd_readdir(fd, p, n, cookie, out) {
      const dir = handles.get(fd)
      if (!dir || dir.inode.type !== directory) return notDir
      const prefix = dir.name ? dir.name + '/' : ''
      const list = [...files.keys()].filter(
        (name) =>
          name.length > prefix.length && name.startsWith(prefix) && !name.slice(prefix.length).includes('/'),
      )
      let used = 0
      for (let i = Number(cookie); i < list.length; i++) {
        const name = list[i],
          v = files.get(name),
          label = utf8.encode(name.slice(prefix.length))
        if (used + 24 + label.length > n) {
          used = n
          break
        }
        put64(p + used, i + 1)
        put64(p + used + 8, v.id)
        put32(p + used + 16, label.length)
        put32(p + used + 20, v.type)
        bytes(p + used + 24, label.length).set(label)
        used += 24 + label.length
      }
      put32(out, used)
      return 0
    },
    path_open(fd, _flags, p, n, flags, rights, _inherited, fdflags, result) {
      const name = path(fd, p, n)
      if (name === null) return denied
      let file = files.get(name)
      if (!file) {
        if (!(flags & 1)) return missing
        const parent = name.split('/').slice(0, -1).join('/')
        if (files.get(parent)?.type !== directory) return missing
        file = entry(regular)
        files.set(name, file)
      } else if ((flags & 5) === 5) return exists
      if (file.file && (rights & 64n || flags & 8)) return denied
      if (flags & 2 && file.type !== directory) return notDir
      if (flags & 8) {
        file.chunks = []
        file.size = 0
      }
      const num = descriptor++
      open(num, file, name)
      if (fdflags & 1) handles.get(num).at = file.size
      put32(result, num)
      return 0
    },
    path_readlink(fd, p, n) {
      return files.has(path(fd, p, n)) ? invalid : missing
    },
    path_link(a, _f, p, n, b, q, m) {
      return move(path(a, p, n), path(b, q, m), true)
    },
    path_rename(a, p, n, b, q, m) {
      return move(path(a, p, n), path(b, q, m), false)
    },
    path_unlink_file(fd, p, n) {
      const name = path(fd, p, n),
        v = files.get(name)
      if (v?.file || v?.type === directory) return denied
      return files.delete(name) ? 0 : missing
    },
  }
  return {
    wasi,
    mount,
    bind(mem) {
      memory = mem
    },
    take(name) {
      const key = clean(name)
      const node = files.get(key)
      if (!node || node.file) throw new Error('Chýba pripravený súbor ' + name)
      files.delete(key)
      return node.blob()
    },
    clear(prefix) {
      for (const [key, file] of files) {
        if (key.startsWith(prefix) && file.type === regular) files.delete(key)
      }
    },
    retain(paths) {
      for (const [key, file] of files) {
        if (file.file && !key.startsWith('maps/') && !paths.has(key)) files.delete(key)
      }
    },
  }
}
