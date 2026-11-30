// A chapter loads the packaged font only when selected. The reserved reader
// origin shares the same immutable font across chapters, including offline.
window.pixevalReaderFont = (function () {
  const key = "NotoSansSC-faa6c9df652116dd";
  let pending, receive;
  function database() {
    return new Promise(function (resolve, reject) {
      const request = indexedDB.open("PixevalReaderFonts", 1);
      request.onupgradeneeded = function () { request.result.createObjectStore("fonts"); };
      request.onsuccess = function () { resolve(request.result); };
      request.onerror = request.onblocked = function () { reject(new Error("font cache unavailable")); };
    });
  }
  async function cached() {
    const db = await database();
    try {
      return await new Promise(function (resolve, reject) {
        const read = db.transaction("fonts").objectStore("fonts").get(key);
        read.onsuccess = function () { resolve(read.result); };
        read.onerror = reject;
      });
    } finally { db.close(); }
  }
  async function store(bytes) {
    const db = await database();
    try {
      const tx = db.transaction("fonts", "readwrite");
      tx.objectStore("fonts").put(bytes, key);
      await new Promise(function (resolve, reject) { tx.oncomplete = resolve; tx.onabort = reject; });
    } finally { db.close(); }
  }
  function packaged() {
    return new Promise(function (resolve, reject) {
      let bytes, index = 0, offset = 0, timeout;
      function fail() { clearTimeout(timeout); receive = null; reject(new Error("font transfer failed")); }
      function ask() {
        timeout = setTimeout(fail, 10000);
        send({fontpart: index});
      }
      receive = function (part) {
        if (part.fontpart !== index || part.offset !== offset) return;
        clearTimeout(timeout);
        try {
          if (!bytes) bytes = new Uint8Array(part.total);
          const raw = atob(part.bytes);
          if (!raw.length || offset + raw.length > bytes.length) return fail();
          for (let i = 0; i < raw.length; i++) bytes[offset + i] = raw.charCodeAt(i);
          offset += raw.length;
          if (offset === bytes.length) { receive = null; resolve(bytes.buffer); }
          else { index++; ask(); }
        } catch (_) { fail(); }
      };
      ask();
    });
  }
  window.addEventListener("message", function (event) {
    if (!receive) return;
    let part;
    try { part = JSON.parse(event.data); } catch (_) { return; }
    if (part && part.document === Number(document.body.dataset.document) && typeof part.bytes === "string") receive(part);
  });
  async function load() {
    try {
      const bytes = await cached();
      if (bytes) return await new FontFace("PixevalNoto", bytes).load();
    } catch (_) { /* A blocked store or an invalid entry can be recovered from the package. */ }
    const bytes = await packaged();
    const face = await new FontFace("PixevalNoto", bytes).load();
    store(bytes).catch(function () {});
    return face;
  }
  return function () {
    if (!pending) pending = load().catch(function (failure) { pending = null; throw failure; });
    return pending;
  };
})();
