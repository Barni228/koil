// Runs in Koil's module as it starts, before its main (see docs/platform.md,
// Web, and CMakeLists.txt's --pre-js). Koil's home dir is kept in the
// browser's storage (IndexedDB): read in before Koil starts, and saved a
// moment after Koil writes it (koilSaveDisk, which web.cpp's saveWebDisk
// calls) and as the page is hidden. What's outside it (/tmp: the
// scratchpad's file, what an import brings in before it's in place, a
// folder's .zip on its way to a download) is in memory alone.
//
// A save makes the browser's storage what this tab has, deleting what it
// hasn't. So nothing is saved once another tab has taken Koil over
// (koilStopped, see index.html), nor if the files couldn't be read as Koil
// started: saving what's here then would delete them.

// Emscripten's HOME, which Rust's home_dir reads.
const koilHome = "/home/web_user";

let koilReadFailed = false;

// What `error` says, whose message a file system error (Emscripten's
// ErrnoError) hasn't.
Module.koilWhy = error => String(error?.message
  || (error?.errno ? `file system error ${error.errno}` : error?.name || error));

// Koil's files can't be kept: says so in the console, and to Koil, which
// shows it (koilOnStorageProblem, set by web.cpp's watchWebStorage), or
// will once it watches (koilStorageProblem).
function koilCantKeep(why) {
  console.error(why);
  Module.koilStorageProblem = why;
  Module.koilOnStorageProblem?.(why);
}

Module.preRun = [].concat(Module.preRun || []);
Module.preRun.push(() => {
  FS.mkdirTree(koilHome);
  koilRoot = FS.mount(IDBFS, {}, koilHome);
  addRunDependency("koil-home");
  FS.syncfs(true, error => {
    if (error) {
      koilReadFailed = true;
      koilCantKeep(`Koil couldn't read its files from the browser's storage (${Module.koilWhy(error)}), so it `
        + "saves nothing now, which would replace them: reload the page to try again");
    } else {
      koilStoredFiles = koilFiles().files;
    }
    removeRunDependency("koil-home");
  });
});

// The home dir, as IDBFS has it mounted, and which file (its number, which
// it keeps as it's renamed) the browser's storage has at each path.
let koilRoot = null, koilStoredFiles = new Map();

// What's in the home dir, by path: IDBFS's `entries` (when each was
// modified), and which file each is (`files`). Not links, which it can't
// store, and which would stop it (one that leads nowhere), or never end
// (one to a dir it's in): nothing in Koil makes one there.
function koilFiles() {
  const entries = {}, files = new Map(), dirs = [koilHome];
  while (dirs.length) {
    const dir = dirs.pop();
    for (const name of FS.readdir(dir)) {
      if (name === "." || name === "..")
        continue;
      const path = `${dir}/${name}`, stat = FS.lstat(path);
      if (FS.isLink(stat.mode))
        continue;
      if (FS.isDir(stat.mode))
        dirs.push(path);
      entries[path] = { timestamp: stat.mtime };
      files.set(path, stat.ino);
    }
  }
  return { entries, files };
}

// Makes the browser's storage what the home dir has, as FS.syncfs does,
// which goes by the paths and when each was modified alone: a file renamed
// to where another was that was modified in the same millisecond, as an
// import's many files are, stayed the other there, and was that after a
// reload. So what another file was at before is stored too.
function koilStore(done) {
  IDBFS.getRemoteSet(koilRoot.mount, (error, stored) => {
    if (error) {
      done(error);
      return;
    }
    try {
      if (FS.lookupPath(koilHome).node !== koilRoot)
        throw new Error("Koil's home folder isn't where it was");
      // Only now, as Koil may have written since the save began.
      const { entries, files } = koilFiles();
      for (const path in entries) {
        if (stored.entries[path] && koilStoredFiles.get(path) !== files.get(path))
          stored.entries[path].timestamp = new Date(0);
      }
      IDBFS.reconcile({ type: "local", entries }, stored, error => {
        if (!error)
          koilStoredFiles = files;
        done(error);
      });
    } catch (error) {
      done(error);
    }
  });
}

// One save at a time (IndexedDB's), and another after it if Koil wrote
// meanwhile. `koilSaved` are what waits for the saves to end (koilSaveNow).
let koilSaving = false, koilSaveAgain = false, koilSaveTimer = 0, koilSaved = [];
let koilKeepAsked = false;

function koilSave() {
  clearTimeout(koilSaveTimer);
  koilSaveTimer = 0;
  if (koilReadFailed || globalThis.koilStopped) {
    koilSavesDone();
    return;
  }
  if (koilSaving) {
    koilSaveAgain = true;
    return;
  }
  koilSaving = true;
  koilStore(error => {
    koilSaving = false;
    if (error)
      koilCantKeep(`Koil couldn't save its files to the browser's storage (${Module.koilWhy(error)})`);
    else
      koilKeep();
    if (koilSaveAgain) {
      koilSaveAgain = false;
      koilSave();
      return;
    }
    koilSavesDone();
  });
}

function koilSavesDone() {
  const waiting = koilSaved;
  koilSaved = [];
  for (const done of waiting)
    done();
}

// Asks the browser to keep the files (persistent storage): without that, a
// browser may delete a site's storage when the disk runs low, and Safari
// does after a week without a visit. Once, after the first save, as Firefox
// asks the user.
function koilKeep() {
  if (koilKeepAsked || !navigator.storage?.persist)
    return;
  koilKeepAsked = true;
  navigator.storage.persisted()
    .then(kept => kept || navigator.storage.persist())
    .catch(error => console.warn("Koil couldn't ask the browser to keep its files:", error));
}

// A moment after the last write, so an apply's steps are saved at once.
Module.koilSaveDisk = () => {
  clearTimeout(koilSaveTimer);
  koilSaveTimer = setTimeout(koilSave, 300);
};

// Saves now, and resolves once it's saved (or can't be): before another
// tab takes Koil over (see index.html).
Module.koilSaveNow = () => new Promise(done => {
  koilSaved.push(done);
  koilSave();
});

// The names of what an import brings in, as they can be here: Emscripten
// cuts one at 255 bytes as it's read from its dir, which nothing is at then,
// so it couldn't be copied, nor deleted, and every import after it failed.
// Browsers give longer ones, as macOS and Windows count characters (a
// Japanese one has 3 bytes each). Cut before its extension, on a character;
// one that's then taken in `dir` gets a number. The same name in the same
// dir is always cut the same, as a folder's is given with each of its files.
Module.koilShortNames = () => {
  const cut = new Map(), taken = new Set(), bytes = text => new TextEncoder().encode(text).length;
  return (dir, name) => {
    const path = `${dir}/${name}`;
    if (bytes(name) <= 255)
      return name;
    if (cut.has(path))
      return cut.get(path);
    const dot = name.lastIndexOf("."), extension = dot > 0 && bytes(name.slice(dot)) <= 32 ? name.slice(dot) : "";
    const stem = Array.from(extension ? name.slice(0, dot) : name);
    for (let n = 1; ; n++) {
      const end = (n > 1 ? ` (${n})` : "") + extension;
      while (bytes(stem.join("") + end) > 255)
        stem.pop();
      const short = stem.join("") + end;
      if (!taken.has(`${dir}/${short}`) && !FS.analyzePath(`${dir}/${short}`).exists) {
        taken.add(`${dir}/${short}`);
        cut.set(path, short);
        return short;
      }
    }
  };
};

// The tab is put away or closed: now, as it may not run again.
addEventListener("visibilitychange", () => {
  if (document.visibilityState === "hidden")
    koilSave();
});
addEventListener("pagehide", koilSave);

// Closing the tab, reloading it or going elsewhere asks first while Koil has
// what that would lose: a file's unsaved text, or changes in the listing
// (`koilUnsaved`, which web.cpp's setWebUnsaved sets), or what it's still
// saving to the browser's storage, a moment as a rule. The browser asks in
// its own words, and only once the page was clicked or typed in.
addEventListener("beforeunload", event => {
  if ((Module.koilUnsaved || koilSaving || koilSaveTimer) && !globalThis.koilStopped)
    event.preventDefault();
});
