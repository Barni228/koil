.pragma library

// What :help says (see HelpPanel), for `help`'s platform: isMac,
// isWindows, web, cmdKey and altKey (modifier keys as the OS writes them),
// fileManager, systemShell and defaultFontFamily. Each section: a title,
// the :help topics that go to it, an optional intro and note, and rows of
// [keys, what they do]. The help folds each to its title; one that's a
// `part` of the section before shows with it, with no fold of its own. `code` in any of them (a key, in keys) is shown in
// the editor's font, on a shade of its own as in a Tip (see CodeText), and
// a `:h topic` outside the keys is a link to that topic, which a click
// goes to: so where a text points to another section, it says `:h` and a
// topic of it (the tests check each goes somewhere).
function sections(help) {
    const isMac = help.isMac, isWindows = help.isWindows, cmdKey = help.cmdKey, altKey = help.altKey;
    const web = help.web;
    // Not in a browser, which keeps it, nor on a Mac, where Cmd+W does.
    const closesOnCtrlW = !isMac && !web;
    const fileManager = help.fileManager, systemShell = help.systemShell;
    const defaultFontFamily = help.defaultFontFamily;
    // The Alt key's name, without altKey's "+".
    const alt = isMac ? "⌥" : "Alt";
    return [
        {
            title: "The listing",
            tags: ["koil", "listing", "list", "entry", "entries", "update", "apply", "-", "g-", "[", "]", "back",
                "forward", "enter",
                "<cr>", "cr", "path", "pattern", "glob", "folder", "dir", "undo", "tab", "<tab>", "g.", "gi",
                "gr", "gs", "sorting", "_", ":_", ":_put", ":_pu", "_put", "_pu", "scratch", "scratchpad",
                "reveal", "finder", "explorer", "openwith", "openw", "open-with",
                "app", "K", "info", "inf", "stat", "permissions", "symlink", "drive", "drives", "preview",
                "pre", "thumbnail", "quicklook", "ql", "quick look"],
            intro: "Koil shows a dir as text, a line per entry: its icon (which hides its ID), two spaces "
                + "and its name, with `/` after a dir's. Edit a name to rename, delete lines to delete, "
                + "copy lines to copy, and write new ones to create (`new.txt`, `new/dir/`). A line cut "
                + "and pasted in another dir moves. Nothing changes on disk until you apply, and changes "
                + "stay while you go to other dirs.",
            rows: [
                ["`" + cmdKey + "S`  `:w`", "Update: read the edits and show the listing again. Only "
                    + "`Space Space` and `Space a` apply them."],
                ["`Space Space`  `:apply`", "Apply the changes, listing them first (Settings can skip that). "
                    + "In a file: save."],
                ["`Space a`  `:conf apply`", "Apply, always listing the changes first (so does File > Apply "
                    + "Changes…)."],
                ["Pending", "What there is to apply, also in other dirs, shows in the status line as you edit, like "
                    + "`2 DELETE · 1 MOVE`; dimmed, it's from before an error that the listing has now."],
                // In a browser it runs on the page's own thread, so nothing shows meanwhile.
                ...(web ? [] : [["`Esc`", "While Koil applies, undoes or copies, which the status line says how "
                    + "far it is with: stop. A file or folder being copied isn't left half copied, what was done "
                    + "stays, and the list comes back with the rest, where `y` goes on and `u` undoes what was "
                    + "done. Only a folder being permanently deleted (see `:h rm`) stops halfway, which keeps "
                    + "what's left of it."]]),
                ["󰄲", "In that list, pick what to apply now (the rest stays, to apply later), or to discard: "
                    + "see `:h pick`."],
                ["`Space u`  `:undolist`", "Undo applies, or single changes of them, picked from all of them, also "
                    + "those of earlier sessions, newest first (`/` searches them, by a file's name say). "
                    + "Picking a change picks the newer ones on the same paths. "
                    + "Deleted files come back from the trash. `d` there deletes them from the history "
                    + "instead, also those that can't be undone any more (see `:h pick`)."],
                ["`u`", "Once there's nothing left to undo: undo the last apply, after listing what that "
                    + "does."],
                ["`Enter`", "Open the dir or file on the line (a renamed one where it is now). A new file "
                    + "is created first, after asking, and so is a copy, so what you change in it isn't "
                    + "in the file it copies. Opening a file that applying copies (or `Space o`, or a "
                    + "shell command) makes the copies first, so they don't get your changes."],
                ["`Space d`  `:rm`", "Permanently delete the entry on the line, not to the trash (see `:h rm`)."],
                ...(web ? [] : [[isMac ? "`⌘V`  `\"+p`" : "`\"+p`", "Paste files copied in " + fileManager
                    + ", as lines like those yanked in another dir: applying copies them here, and leaves them where "
                    + "they are" + (isWindows ? ", but moves those you cut there (if you delete the line of one, it "
                        + "stays where it was)" : "") + ". You can rename them first. "
                    + (isMac ? "" : "(`Ctrl+V` does too while typing, and `Shift+Insert` always.) ")
                    + "In a file, it pastes their names."]]),
                ...(isMac && !web ? [["`⌘⌥V`", "Paste files copied in Finder to move them here, as `⌘⌥V` does there, "
                    + "or lines you copied in another dir with `⌘C`. If you delete the line of one, it stays "
                    + "where it was."]] : []),
                ["`Space r`  `:reveal`", "Show the entry on the line in " + fileManager + " (from the path field, the "
                    + "open dir; in a file, the file; in the scratchpad, the entry pasted on the line, or "
                    + "the path under the cursor)."],
                ["`Space o`  `:open`", "Open the entry on the line in its default app, as a double-click in "
                    + fileManager + " does (from the path field, the open dir; in a file, the file; in the "
                    + "scratchpad, as `Space r`)."],
                ["`Space O`  `:openwith`", "Open the entry on the line (as `Space o` takes it) with another app: "
                    + "a list of those that can open it, as " + fileManager + "'s Open With has them, its default "
                    + "app first. Typing searches them at once: `Enter` (or a double-click) opens it with the app "
                    + "the cursor is on, the first that has what's typed (`code Enter`), and `Tab` picks several "
                    + "(see `:h pick`). `:openwith app` opens it with the app of that name, or whose name starts "
                    + "with it, or has it (`:openw code`), and lists them if there are several. If no app "
                    + "listed is, it opens it with the app you named all the same, as an app can open files "
                    + "it isn't listed for: "
                    + (isWindows ? "a program on the PATH, or one Windows knows by name (`:openwith notepad`), "
                        + "or its path" : "any app's whole name (`:openwith Preview`), or its path") + "."],
                ["`K`  `:info`", "Show all about the entry on the line: its path, what it is (a symlink's target), "
                    + "its size (a dir's is counted, but "
                    + (isWindows ? "a drive's root shows the drive's" : "a volume's top dir, like `/`, shows the volume's")
                    + " capacity and what's available instead), what a dir has, its times, "
                    + (isWindows ? "and its attributes" : "permissions, owner and group, and flags")
                    + " (from the path field, the open dir; in a file, the file; in the scratchpad, the "
                    + "entry pasted on the line, or the path under the cursor). The box stays while you "
                    + "move (`j`, `k`), showing the entry you're on, until `Esc`."],
                // A browser has no thumbnails.
                ...(web ? [] : [["`Space p`  `:preview`", "Show or hide the preview pane, right of the listing, "
                    + "with what the entry on the line is: a text file's first lines, a folder's entries (and how "
                    + "many), what's in a zip (a `.jar` is one too), or else a picture of it"
                    + (isMac ? " as Finder shows it (a photo, a video's frame, a PDF's first page)"
                        : isWindows ? " as Explorer shows it (a photo, a video's frame)" : "")
                    + ", or if there's none, its icon, type, size and when it was modified"
                    + (isWindows ? " (and a program's version and who made it; a song always has those, with its length, title "
                        + "and artist, and its cover)"
                        : isMac ? " (a song always has those, with its length, title and artist, and its cover, and so has "
                        + "an app, with its version)" : "")
                    + ". What's kept in the cloud and isn't downloaded stays so, and says so. "
                    + "It follows the cursor (in the scratchpad, as `Space r` takes it), and doesn't scroll: "
                    + "`Enter` opens the file. A window opens "
                    + "without it (View > Preview shows it too). Drag its edge to resize it, which is saved (as "
                    + "Settings' Preview width), or `:set pvw=30` for 30% in this window (see `:h pvw`). "
                    + "Double-clicking the edge, `:settings pvw&` or Settings' reset button puts back 40%."]]),
                // Quick Look is macOS's; Windows has other apps for it.
                ...(isMac && !web ? [["`Space P`  `:quicklook`", "Show the entry on the line in Quick Look, as "
                    + "Finder's `Space` does (in a file, the file; in the scratchpad, as `Space r`): to play a "
                    + "video, page through a PDF, zoom or go full screen. It shows the entry you move to (`j`, `k`), "
                    + "as Koil keeps the keys, until `Space`, `Esc` or `Space P` again (`:ql` is short for it, "
                    + "and File > Quick Look, `" + cmdKey + "Y`, does it too)."]]
                    : isWindows && !web ? [["`Space P`  `:quicklook`", "Show the entry on the line (in a file, the "
                    + "file; in the scratchpad, as `Space r`) in PowerToys' Peek (PowerToys 0.96 or later), or in "
                    + "QuickLook (also the Microsoft Store's), to play a video or page "
                    + "through a PDF (File > Quick Look does it too). With both installed, it's QuickLook "
                    + "if it's running, else Peek if it's enabled and PowerToys is running, else QuickLook, or the "
                    + "one you pick in Settings (see "
                    + "`:h previewer`). QuickLook shows the entry you move to (`j`, `k`), as Koil keeps the keys, "
                    + "until `Space`, `Esc` or `Space P` again. Peek takes the keys, and `Esc` there closes it."]] : []),
                ["`!`", "Run a shell command on the entry on the line (or the marked ones: see `:h m`): "
                    + "`!git add` or `!rm`, then `Enter` (see `:h !`)."],
                ["`Shift+Enter`", "Vim's `Enter`: the first character of the next line."],
                ["`-`", "Open the dir above (`3-`: three up)"
                    + (isWindows ? ", and above a drive's root (`C:/`), the drives, at `/`" : "")
                    + ". In a file: back to the listing, and in the scratchpad, to where you were (`3-`: and "
                    + "`-` twice more from there)."],
                ["`g-`  `:folder`", "Open the dir the entry on the line is in, with the cursor on it: that of a "
                    + "file you found (see `:h find`), or that a pattern lists. `[` goes back. In a file: its own "
                    + "dir, where `-` goes back to what you opened it from (in a zip, the zip's). In the "
                    + "scratchpad: that of the entry pasted on the line, or of the path under the cursor."],
                ["`[`  `]`", "Back to the dir you stopped at before (`3[`: three back), and forward again, as "
                    + "a browser's back and forward, but not through the dirs you only passed with `Enter` "
                    + "or `-`: only those you did something in (an edit, a file opened, a yank, `m`, `K`, a "
                    + "shell command, an apply), typed the path of, or left by typing one (so do "
                    + (isMac ? "`Cmd+[` and `Cmd+]`, and the mouse's buttons"
                        : "`Alt+Left` and `Alt+Right`, the mouse's buttons, and a keyboard's Back and Forward keys")
                    + "), with the cursor where it was "
                    + "there. As vim's `Ctrl-O`, going to another dir keeps those `]` would go forward "
                    + "to: the dir you leave and the new one go after them, so `[` still reaches each "
                    + "dir, once. In a file or the "
                    + "scratchpad, `[` goes back as `-` does."],
                ["`Space f`  `:find`", "Find files and folders by words in their names, which show as you type "
                    + "(see `:h find`). `Space F` finds them in all of your home folder."],
                ["`Space j`  `:z`", "Go to a folder you were in lately, picked from a list, or with `:z "
                    + "words`, the best one that has them (see `:h recent`)."],
                ["`_`", "The scratchpad (from a file too): text of your own, never saved, kept as you left "
                    + "it until its window closes. `_` or `-` there goes back to where you were, a file with its "
                    + "unsaved changes, and a listing with its errors, which nothing else opens over until "
                    + "they're fixed. In a command, `%` is a file of its text (`!wc -w`), and `<cfile>` "
                    + "the path under the cursor (`:!rm <cfile>`). Entries pasted there look and work as in "
                    + "the listing: colored, with where a link points after the line, and the dir of one "
                    + "that isn't in the open dir. `Enter`, `gf`, `gh`, `g-`, `K`, `Space r`, `Space o` and `!` "
                    + "take the one on the line, its icon counts as indentation (`^`, `I` and `gg` go to "
                    + "the name, and `w` and `b` past it; `0` to the icon), and `!` with a count, a selection or marked lines types "
                    + "`<cfile>` for a command on them (`Vj!`, then `git add`)."],
                ["`:_`", "Show the scratchpad, or stay in it, where `_` would leave it: for a shortcut "
                    + "that should end up there wherever it's run."],
                ["`:_put`  `:_pu a`", "Put what `p` would paste (or register `a`) after the scratchpad's "
                    + "last line, as lines, without showing it, and say how many lines went: a shortcut of "
                    + "`:_pu<CR>` puts what you yanked aside. Entries keep their IDs, and `u` there takes it "
                    + "back."],
                ["icons", "The cursor skips each line's icon and the spaces after it, so `0` goes to the "
                    + "name. `Backspace` there clears the icon (the entry becomes new), then joins lines."],
                ["quitting", "`ZZ` applies the changes, as `Space Space` does, then quits; `:conf q` always "
                    + "asks first. In a file, quitting goes back to the listing while it has changes, where both "
                    + "ask (`:qa!` still quits)."],
                ["path", "The field at the top: a dir or a glob, like `~/src/**/*.rs` (a regex with `:set "
                    + "regex`). Write `/`, also on Windows: in a pattern, `\\` escapes."
                    + (isWindows ? " `/` alone is the drives, and `t:` drive T's root." : "")],
                ["glob", "A dir matches with its `/`: `*` is only files, `*/` only dirs, `{*,*/}` both. "
                    + "`*` skips names starting with `.`, but `.*` and `**/.env` show them. Case is ignored "
                    + "unless it has an uppercase letter (so does a regex)."
                    + (isMac && !web ? " From above `~/Library`, `**` doesn't search it, unless hidden entries "
                        + "are shown (`g.`) or it's named, like `~/Lib*/*`." : "")],
                ["`Enter`  `Shift+Enter`", "In the path field: open it and go to the listing, or open it and "
                    + "stay."],
                ["`k`  `j`", "In the path field: the dirs listed before (`↑` and `↓` while typing)."],
                ["`Tab`", "Go between the listing and the path field (so does a click)."],
                ["`Tab`  `Shift+Tab`", "While typing a path: complete the dir, like a shell (if none starts "
                    + "with what's typed, one with its letters in order: `myt` gives `my_tools`)"
                    + (isWindows ? ", or a drive: `t` gives `T:/` (with the dirs starting with `t`)" : "")
                    + ". With several to pick from, they go through them, and `Enter` takes one."],
                ["`g.`  `gi`  `gr`", "Toggle `:set hidden`, `gitignore` and `regex`, like the buttons beside "
                    + "the path."],
                ["`gs`", "Sort: shows by what, then a key picks it, like `gss` by size (biggest first) and "
                    + "`gsS` the other way round, or `gsd` by size on disk (what files take up: less if "
                    + "compressed, a whole block if small" + (isWindows
                        ? "; slower, as each folder is read again" : "") + "), or `gsi` by how many files and "
                    + "folders are in each folder, at any depth. Dirs stay first. By a size, items or a "
                    + "date, each line shows it after its end. What a dir has is counted in the background, "
                    + "its dots coming and going until it is; once all are, the dirs are sorted by them."],
                [isMac ? "`⇧⌘O`" : "`Ctrl+Shift+O`", "Open a folder (`" + cmdKey + "O`: a file)."]
            ].concat(web ? [] : [
                [isMac ? "`⌘N`" : "`Ctrl+Shift+N`", "A new window, listing the same folder (without the "
                    + "changes, which stay in their window) with the same `:set` options. From then on, each "
                    + "has its own listing and changes, file, scratchpad, registers and options. `:q` closes "
                    + "it, and Koil quits with the last one."]
            ])
        },
        {
            title: "Options (:set)",
            tags: ["set", "se", "options", "option", "fontsize", "fs", "guifont", "gfn", "font",
                "number", "nu", "relativenumber", "rnu", "syntax", "syn", "wrap", "visualwhitespace", "vws", "whitespace",
                "sidescrolloff", "siso", "hidden", "hid",
                "gitignore", "ignore", "regex", "re", "sort", "sortreverse", "sr", "dirsfirst", "df", "findskip", "autosave", "as",
                "autopairs", "ap", "autoindent", "ai", "colors", "theme", "shellenv", "guipty", "previewwidth",
                "pvw", "previewer", "readonly", "ro", "noreadonly", "noro", "read-only", "modifiable", "E21", "fileformat", "ff"],
            intro: "`:set` alone lists the options that aren't at their default. Several can be set at "
                + "once: `:set nu rnu fs=18`. They last until the window closes; `:settings` saves them (see `:h settings`).",
            rows: [
                ["`fontsize`  `fs`", "Font size in pixels, 6 to 72. Default 16."],
                ["`guifont`  `gfn`", "An installed monospaced font. Default `" + defaultFontFamily
                    + "` (comes with Koil). Icons show in any font."],
                ["`number`  `nu`", "Line numbers."],
                ["`relativenumber`  `rnu`", "Line numbers counted from the cursor's line."],
                ["`syntax`  `syn`", "Color files and the scratchpad: strings, numbers, comments, paths and URLs. "
                    + "`:syntax off` and `:syntax on` turn it off and on too."],
                ["`wrap`", "Wrap a line too long for the window: after a space, a `_` or where a word starts or "
                    + "ends (but not before a `,`, `.`, `-`, `_`, `/` or `)`), else anywhere, and in the listing "
                    + "never after the icon alone. Questions (what to apply or undo) and the hover box wrap so too. "
                    + "View > Word Wrap (`" + altKey + "Z`) toggles it too. Then `gj` and `gk` go "
                    + "a row down or up, the page keys and `Ctrl-E` count rows, and nothing scrolls sideways."],
                ["`visualwhitespace`  `vws`", "In visual mode, show the selection's spaces as `·`, its tabs as "
                    + "`→` and its line breaks as `¬` (another kind of space, like an em space, as `␣`). "
                    + "Default: the one in Settings (on)."],
                ["`sidescrolloff`  `siso`", "Columns kept in view beside the cursor. Default 4."],
                ["`shell`  `sh`", "The shell `:!` runs commands in: a path, or a name on the PATH, like "
                    + "`:set sh=bash`. Default: the one in Settings, else `" + systemShell + "`."],
                ["`hidden`  `hid`", "Show entries starting with `.`."],
                ["`gitignore`  `ignore`", "Hide what git ignores, and `.git`."],
                ["`regex`  `re`", "Read the path as a regex, not a glob. `,` is any character but `/`. It "
                    + "can look around, as a search's (see `:h search`): `,*(?<!\\.min)\\.js`. One that starts "
                    + "with `(?!…)` leaves dirs out, unsearched: `(?!(.*/)?target/).*\\.rs`."],
                ["`sort`", "What the listing is sorted by (see `:h gs`), like `:set sort=size`: `name`, "
                    + "`natural`, `extension`, `size`, `disk`, `items`, `modified`, `created` or `accessed`. Default "
                    + "`name`. While it's what words find, its own: `match`, the best first, until something "
                    + "else is listed (see `:h find`)."],
                ["`sortreverse`  `sr`", "Sort the other way round."],
                ["`dirsfirst`  `df`", "Folders before files, else sorted with them. Sorted by size, a folder "
                    + "goes after the files until its size is counted; by `items`, folders always go first. "
                    + "Default: the one in Settings (on)."],
                ["`findskip`", "The folders and files `Space f` leaves out, with what's in them (see `:h find`): "
                    + "whole names, between commas, where a `*` is any text, like `:set findskip=node_modules,*.tmp`. "
                    + "`findskip+=target` adds a name, and `-=` takes one out. `:skips` lists the ones worth it. "
                    + "Default: the one in Settings (none)."],
                ...(web ? [] : [["`previewwidth`  `pvw`", "How much of the window's width the preview pane "
                    + "takes, in percent, 10 to 90 (see `:h preview`). Default: the one in Settings (40), which "
                    + "dragging the pane's edge changes."]]),
                ...(isWindows && !web ? [["`previewer`", "The app `Space P` shows an entry in (see `:h quicklook`): "
                    + "`peek` (PowerToys' Peek), `quicklook`, or `auto`: QuickLook if it's running, else Peek if "
                    + "it's enabled and PowerToys is running, else QuickLook. If the one it says isn't installed, it's the other. Default: the "
                    + "one in Settings (`auto`)."]] : []),
                ["`autosave`  `as`", "Save a file a second after each change made out of insert mode, and before "
                    + "it's left (where Koil would ask), the window closes or loses the keys to another app "
                    + "or Koil window, or a shell command runs. Not the "
                    + "listing, which applying saves, nor the scratchpad. Default: the one in Settings (off)."],
                ["`autopairs`  `ap`", "Typing a bracket or quote puts in what closes it (see `:h autoclose`). "
                    + "Default: the one in Settings (on)."],
                ["`autoindent`  `ai`", "A new line starts with the indent of the one above it, or a level more "
                    + "or less (see `:h indenting`). Default: the one in Settings (on)."],
                ["`spell`  `spellcode`  `spellnames`", "Underline misspelled words: in text and code's comments, "
                    + "in code's names and strings too, and in the listing's names (see `:h spelling`). Default: "
                    + "those in Settings (off, on and off)."],
                ["`readonly`  `ro`", "Read-only: files and the listing can't be edited (`E21`), until `:set noro`. "
                    + "Moving, searching and yanking work as ever, and changes made before can still be saved "
                    + "or applied. The status line says `READ-ONLY`. The scratchpad never is, and what's in a "
                    + "zip always is (see `:h zips`)."],
                ["`fileformat`  `ff`", "What ends the file's lines: `unix` (`\\n`), `dos` (`\\r\\n`, Windows') or `mac` "
                    + "(`\\r`, an old Mac's). It's the file's own, as it was read, and setting it changes them all "
                    + "once it's saved: `:set ff=unix`. `u` doesn't take that back."],
                ["`theme`", "`system` (the system's), `light` or `dark`, in every window, as it's Koil's, until Koil "
                    + "quits or it's set again. Default: the one in Settings (`system`)."],
                ["`confirm`", "When applying asks first: `always`, `deleting` (when it would delete something) "
                    + "or `never`. Default: the one in Settings (`always`)."],
                ...(isMac && !web ? [["`shellenv`", "Shell commands (`:!`) get the environment your shell has in "
                    + "a terminal, `.zshrc`'s too. Default: the one in Settings (off)."]] : []),
                ...(!isWindows && !web ? [["`guipty`", "Shell commands (`:!`) write to a terminal of Koil's, "
                    + "in color and with their progress bars; off, to a pipe, where most write neither. "
                    + "Default: the one in Settings (on)."]] : [])
            ],
            note: "An entry with changes is shown even if it's hidden or ignored."
        },
        {
            title: "Setting an on/off option",
            part: true,
            tags: [],
            rows: [
                ["`:set nu`", "Turn it on."],
                ["`:set nonu`", "Turn it off."],
                ["`:set nu!`  `:set invnu`", "Toggle it."],
                ["`:set nu?`", "Show it: `number` or `nonumber`."],
                ["`:set nu&`", "Back to what Settings says."]
            ]
        },
        {
            title: "Setting a number option",
            part: true,
            tags: [],
            rows: [
                ["`:set fs=16`  `:set fs:16`", "Set it."],
                ["`:set fs+=2`  `fs-=2`  `fs^=2`", "Add, subtract, multiply."],
                ["`:set fs`  `:set fs?`", "Show it: `fontsize=16`."],
                ["`:set fs&`", "Back to the size in Settings."]
            ]
        },
        {
            title: "Setting the font",
            part: true,
            tags: [],
            rows: [
                ["`:set gfn=Monaco`", "Set it."],
                ["`:set gfn=Fira\\ Code`", "A backslash before a space."],
                ["`:set gfn`  `:set gfn?`", "Show it: `guifont=Monaco`."],
                ["`:set gfn&`  `:set gfn=`", "Back to the font in Settings."]
            ],
            note: "Zoom and `:set` last until the window closes (`theme` until Koil quits). Settings (`" + cmdKey
                + ",`) holds what Koil starts with and `&` goes back to, which `:settings` sets too."
        },
        {
            title: "Saved settings (:settings)",
            tags: ["settings", ":settings", "sett", ":sett", "saved", "startdir"],
            intro: "`:settings` takes what `:set` does, but for the settings Koil saves and starts with (those "
                + "Settings shows), and uses them now too: `:settings fs=15 nowrap theme=dark`. `fs?` shows "
                + "the saved one, and `&` goes back to Koil's own default. Alone, it opens Settings (`Space ,`). "
                + "Only `:set` has `sidescrolloff`, `hidden`, `gitignore`, `regex`, `sort`, `sortreverse` and `readonly`, "
                + "which aren't saved.",
            rows: [
                ["`fontsize`  `theme` …", "The other options, as `:set` takes them (see `:h set`)."],
                ["`startdir`", "The folder Koil lists when it's opened without one, written as in the path field "
                    + "(a pattern works too), from the next start: `:settings startdir=~/src`. Empty (the "
                    + "default) for your home folder."]
            ]
        },
        {
            title: "Commands",
            tags: ["commands", "command", "ex", "w", "write", "w!", "write!", "quit", "wq", "wq!", "x", "x!",
                "confirm", "conf", "noh", "nohlsearch", "help", "h", "history", "e", "edit", "e!", "edit!", "reload", "favorite", "favorites",
                "bookmark", "bookmarks", "norm", "normal", "norm!", "normal!", "-c", "startup", "sav", "saveas",
                "sav!", "saveas!", "save as", "cmdline-completion", "c_<tab>", "wildmenu", "line ends", "crlf"],
            rows: [
                ["`:e path`", "Open a file, or list a dir or pattern, like `:e ~/src`, read as the path field "
                    + "reads it, from the open dir, or a share's (`:e smb://nas/media`: see `:h shares`). "
                    + "As a shortcut (`:e ~/src<CR>`: see `:h shortcuts`), a key "
                    + "opens a dir from anywhere. `:e! path` drops a file's unsaved changes."],
                ["`:e`  `:e!`", "Read the file again from disk (`:e!` dropping its unsaved changes, which `u` "
                    + "brings back). In the listing: update, then read the dir again, for what changed "
                    + "there that Koil wasn't told. A file that changes on disk is read again "
                    + "by itself, as a change `u` takes back, and if you changed it too, Koil asks first."],
                ["`:w`  `:w!`", "Save (in the listing: update, as `" + cmdKey + "S`; `Space Space` applies). If "
                    + "something else changed the file on disk since Koil read it, Koil asks first; `:w!` "
                    + "saves over it without asking, as do `:wq!` and `:x!`."],
                ["Line ends", "A file is saved with those it had: Windows' (`\\r\\n`) too, also on the lines you "
                    + "add; `:set ff=dos` or `ff=unix` changes them. If only some of its lines have those, each `\\r` shows as a box, which `:%s/\\r$//` "
                    + "takes out."],
                ["`:sav path`", "Save as another file, from the open dir (`~` is the home dir), and show it in "
                    + "its place, as File > Save As…: not over a file, but with `:sav! path`."],
                ["`:wq`  `:x`", "Save and quit (in the listing: update and quit, as `:q`)."],
                ["`ZZ`", "Save and quit (in the listing: apply, as `Space Space`, and quit)."],
                ["`:q`  `:qa`", "Quit, unless there are unsaved changes: close the window, and Koil with the "
                    + "last one."],
                ["`:q!`  `ZQ`", "Quit without saving."],
                ["`:qa!`", "Quit without saving anything."],
                ["`:conf q`  `:confirm q`", "Quit, asking whether to save first (`y`, `n`, or `c` to cancel), or at "
                    + "once with nothing to save." + (web ? "" : " The window's close button ("
                    + (isMac ? "`⌘W`" : "`Ctrl+W` or `Ctrl+Shift+W`") + ") asks so too, and so does quitting Koil, "
                    + "in each window.")],
                ["`:42`  `:$`  `:+3`", "Go to line 42, the last line, or 3 lines down."],
                ["`:!cmd`", "Run a shell command (see `:h !`)."],
                ["`:s/old/new/`  `:%s/old/new/g`", "Replace on the line, or every match in the file (see `:h s`)."],
                ["`:g/pat/`  `:v/pat/`", "Mark the lines with a match, or without one, for `d`, `A` or `@q` to act "
                    + "on them all; `:g/pat/d` runs a command on each (see `:h :g`)."],
                ["`:d`  `:3,5d`  `:d a`", "Delete the line, or lines 3 to 5, as `dd` does (into register `a`)."],
                ["`:noh`", "Clear the search highlights (so does `Esc` in normal mode)."],
                ["`:reg`  `:reg [names]`", "List the registers to pick from, e.g. `:reg a0`, each with its first "
                    + "lines, after its name (`\"a`) and, dimmed before that, what it holds: `c` characters, "
                    + "`l` lines or `b` a block. Typing searches them at once, their names and each line they "
                    + "hold (`\\v^r`: a line that starts with `r`): the one you name (`a` or `\"a`) comes "
                    + "first, so `a` `Enter` pastes `a`. `Enter` pastes "
                    + "the one the cursor is on after the cursor, as `p` does (`y` the picked ones, as one). "
                    + "`Esc` gives the list its keys, where `d` clears it (or the picked ones), and `u` brings "
                    + "back what you cleared last. Its other keys "
                    + "are any list's: see `:h pick`."],
                ["`:apply`  `:open` …", "Each key starting with `Space`, and `K`, is a command too, for a "
                    + "shortcut or `koil -c` to say what it does: `:apply`, `:confirm apply`, `:undolist`, "
                    + "`:rm`, `:reveal`, `:open`, `:openwith`, `:preview`, " + ((isMac || isWindows) && !web ? "`:quicklook`, " : "")
                    + "`:z`, `:shortcuts`, `:settings` and `:info` (see `:h space`)."],
                ["`:norm keys`", "Press keys, as a macro does, like `:norm gss` (keys such as `<CR>` and `<Esc>` "
                    + "written as in a shortcut: see `:h keynames`). With a range, on each line, from its start (`:%norm A;`). "
                    + "`:norm!` leaves your shortcuts out."],
                ["`koil -c 'cmd'`", "Run a command once Koil has opened, like `koil ~/src -c 'set sort=size'`. "
                    + "Several `-c`s run in turn."],
                ["`:h`  `:help [topic]`", "This help, its sections folded to their titles, with the topic's "
                    + "unfolded, e.g. `:h set`, `:h macros`, `:h g` (the keys starting with `g`), or a key, "
                    + "like `:h gJ`. One written in a text, in blue, is a link: a click goes to it "
                    + "(`Ctrl-O` goes back), or from another window or a question, shows it in a help "
                    + "window of its own."],
                ["`Enter`  `Space`  `Tab`", "In the help: unfold or fold the section the cursor is on, as a click on "
                    + "its title does (`l` unfolds it and `h` folds it; so do `za`, `zo` and `zc`). `j` and "
                    + "`k` move the cursor over the titles, through an unfolded section's text first. A "
                    + "search (`/`) unfolds the section it goes to."],
                ["`zR`  `zM`", "In the help: unfold every section, or fold them all."],
                ["`↑`  `↓`", "In the command line: earlier and later commands (or searches), also those left "
                    + "with `Esc`."],
                ["`Tab`", "In the command line: complete a command's name, `:set`'s and `:settings`' options "
                    + "and their values (`:set sort=<Tab>`), a `:h` topic, a file or folder after `:e`, or in a `:!` "
                    + "command a program on your `PATH` or a file or folder (escaped for the shell), as far as "
                    + "it can, then list them: `Tab` and `Shift-Tab` go through them, `Enter` takes one, `Esc` "
                    + "closes them."],
                [closesOnCtrlW ? "`Ctrl-U`" : "`Ctrl-U`  `Ctrl-W`", "In the command line: delete to the start"
                    + (closesOnCtrlW ? "." : ", or a word back.")],
                [isMac ? "`⌥←`  `⌥→`  `⌘←`  `⌘→`" : "`Ctrl+←`  `Ctrl+→`  `Home`  `End`",
                    "In the command line, as in a text field: a word back or on, and to the start or the end. "
                    + "With `Shift`, or the mouse, they select. " + (isMac ? "`⌥⌫`" : "`Ctrl+Backspace`")
                    + " deletes a word."],
                [isMac ? "`⌘A`  `⌘C`  `⌘X`  `⌘V`" : "`Ctrl+A`  `Ctrl+C`  `Ctrl+X`  `Ctrl+V`",
                    "In the command line: select all of it, copy or cut what's selected, and paste the "
                    + "clipboard, as one line."],
                ["`@:`", "Run the last command again."],
                ["`q:`  `Ctrl-F`", "Edit earlier commands as text, with every key, then run one (see `:h q:`)."]
            ]
        },
        {
            title: "The command-line window",
            tags: ["q:", "q/", "q?", "cmdwin", "command-line-window", "cmdline-window", "c_ctrl-f", "c_<c-f>"],
            intro: "Earlier commands, or searches, as lines of text, to edit with every key and run, "
                + "as in vim.",
            rows: [
                ["`q:`  `q/`  `q?`", "Open the window over the bottom of the editor: the commands typed before "
                    + "(or the searches), a line each, the newest last, then an empty line for a new one, "
                    + "with the cursor on it."],
                ["`Ctrl-F`", "In the command line: the same, with what's typed as the last line, the cursor "
                    + "where it was."],
                ["`Enter`", "In the window, in normal mode or while typing: close it and run the line the "
                    + "cursor is on, where it was opened from. It goes in the history, as one typed."],
                ["`Ctrl-C`", "Close it and take the line to the command line, to go on there"
                    + (isWindows ? " (with nothing selected, or it copies)." : ".")],
                ["`:q`", "Close it, running nothing. Edits to other lines don't change the history. "
                    + "Commands that would leave the window, like `:w`, `:e` or `:!`, aren't done there "
                    + "(vim's E11), and clicking elsewhere closes it."]
            ]
        },
        {
            title: "Links",
            tags: ["gf", "gx", "link", "links", "url", "urls", "cmd-click", "ctrl-click", "open", "browser"],
            intro: "A URL or a path in a file (or the scratchpad) opens from where it's written. A relative path is "
                + "looked for in the file's dir, then in the open dir.",
            rows: [
                ["`gf`", "Open the file or dir under the cursor in Koil (a dir is listed), or a URL in the browser. "
                    + "Not on a URL or a path, it takes the file name there or after it, like vim's. In the "
                    + "listing (and on a line pasted from it): the entry on the line, as `Enter`."],
                ["`gx`", "Open the file, dir or URL under the cursor in its default app. In the listing (and on a "
                    + "line pasted from it): the entry on the line, as `Space o`."],
                ["`" + cmdKey + "click`", "Open the URL or path under the pointer, as `gf`. Holding `" + cmdKey.replace("+", "")
                    + "` underlines the one under the pointer. In the listing (and on a line pasted from it): "
                    + "the entry."],
                ["visual", "In visual mode, `gf` and `gx` open what's selected."]
            ]
        },
        {
            title: "Shell commands",
            tags: ["!", "g!", "g!!", ":!", ":!!", ":_!", "_!", "shell", "sh", "filter", "%", "%:p", "%:h", "%:t",
                "%:r", "%:e", "<cfile>", "cfile", "terminal", "run", "pty"],
            intro: "`:!cmd` runs `cmd` in the shell (`:set shell`, or Settings), in the dir that's open, like "
                + "`:!git status`. What it writes shows in the status line, or in a box like this one if it's "
                + "longer (`:_!cmd`: in the scratchpad). One that takes a while shows what it writes in the "
                + "box as it comes, like its progress. `Esc` stops it."
                + (isWindows || web ? "" : " It writes to a terminal as big as the box (`:set guipty`), in color "
                    + "and with its progress bars, as in a terminal app; one that takes over the screen, like "
                    + "`vim` or `htop`, is stopped."),
            rows: [
                ["`!`", "Types `:! %` with the cursor before the `%`, for a command on the entry on the "
                    + "line, like `git add` then `Enter` (in a file, on the file; in the scratchpad, on the "
                    + "entry pasted on the line, or else on its file). With a "
                    + "count (`3!`), in visual mode or with lines marked (`m`), the range of those lines: in "
                    + "the listing, `%` is their entries, in the scratchpad `<cfile>` is the entries "
                    + "pasted on them (or the paths written), and in a file they're put through the "
                    + "command, as `g!` does."],
                ["`g!`", "Vim's `!`: `g!!` or `g!ip` types the range of those lines (in visual mode, the "
                    + "selection's), which go through the command you type, like `sort`, and its output "
                    + "takes their place (in the listing, as new entries)."],
                ["`%`", "The entry on the line (from the path field, the open dir, or a pattern's "
                    + "entries, as a shell's glob gives them), or in a file, the file, quoted for the shell. "
                    + "In the scratchpad, a file of its text, which then goes back in it (`!echo hi >> %`: "
                    + "`u` takes it back). With a range, in the listing, the entries on its lines. `\\%` is a "
                    + "`%`, as in `:!date +\\%F`."],
                ["`<cfile>`", "The path or URL under the cursor, as `gf` opens it (`" + cmdKey + "click` "
                    + "underlines it), or else the file name there; in the listing, the entry, as `%`. With a "
                    + "range, the first on each line, like `:'<,'>!rm <cfile>` on what `:_!find` wrote. "
                    + "`\\<cfile>` is a `<cfile>`."],
                ["`%:p`  `%:h`  `%:t`", "Its full path, the dir it's in, its name (`<cfile>:t` too)."],
                ["`%:r`  `%:e`", "It without its extension, and its extension (`%:t:r`: its name without it)."],
                ["`:.,+2!cmd`  `:'<,'>!cmd`", "As in vim: put the lines through it, and its output in "
                    + "their place (`:%!sort`). In the listing, one with `%` is run on the entries on those "
                    + "lines instead (`:'<,'>!git add %`), and anywhere, one with `<cfile>` on their paths."],
                ["`:_!cmd`", "Put what it writes in the scratchpad, in place of its text (`u` brings that "
                    + "back), like `:_!git log`. With a range, the lines go to it but stay, or with `%` in "
                    + "the listing, or `<cfile>`, it's on their entries. Forgot it? `_` in the box of a "
                    + "`:!cmd` that's done puts what it wrote there, or `:_put !` after the scratchpad's text "
                    + "(see `:h \"!`)."],
                ["`:!!`", "Run the last command again."]
            ],
            note: "A command can't read what you type: one that asks (`rm -i`) gets no answer, and one "
                + "that asks for a password (`sudo`) fails." + (isWindows || web ? ""
                    : " Its pager is `cat`, so `git log` and `man` write all of it.")
        },
        {
            title: "Search",
            tags: ["search", "/", "?", "regex", "regexp", "pattern", "lookbehind", "lookahead", "find bar", "replace", "n", "*",
                "gn", "gN", "g/", "\\%V"],
            rows: [
                ["`/pattern`  `?pattern`", "Search forward or backward, with regexes as Perl's (`\\bword\\b`, "
                    + "`\\d{3}`), not vim's. Case counts only if there's an uppercase letter. After an operator, "
                    + "up to the match: `d/foo` deletes up to `foo`, `c?bar` changes back to `bar`, and `.` "
                    + "looks for it again."],
                ["`(?<!a)b`  `(?<=a)b`", "A `b` that isn't after an `a`, or one that is. What it looks "
                    + "behind for can be `ab|c`, but not `a+` (in the path it can). `b(?!a)` and `b(?=a)` "
                    + "look ahead."],
                ["`(?i)`  `\\p{L}`  `\\1`  `a++`", "Ignore case from there on, any letter (`\\x{1F600}` "
                    + "is a character by its number), what the first group took, and an `a+` that gives "
                    + "nothing back."],
                ["`\\V`  `\\v`", "At the start, as vim's: search for the rest as it is, not as a regex "
                    + "(`/\\V1.5*2`), or as a regex, which it is anyway (the regexes stay these). Anywhere "
                    + "else they're a line break, and any other character."],
                ["`\\%V`", "Anywhere in it, as vim's: only the matches all in the selection, or else the "
                    + "last one (`gv`'s), for `n`, `N`, `gn`, `ga` and `:s` too (`:%s/\\%Vfoo/bar/g`). Vim's "
                    + "needs only the character where it is in it (`\\%Vfoo\\%V` for all of `foo`)."],
                ["`g/`", "Search in what a motion goes over: `g//` the line (`3g//` three), `g/ip` the "
                    + "paragraph, `g/i{` inside braces; in visual mode the selection, and the marked lines. It "
                    + "makes that the last selection and types `/\\%V` for you, so `n` and `N` stay in it, "
                    + "and `gv` selects it."],
                ["`n`  `N`", "Next or previous match."],
                ["`gn`  `gN`", "Select the match the cursor is on, or else the next (or previous) one. After an "
                    + "operator, act on it: `cgn` changes it, and `.` then changes the next one (see `:h gn`)."],
                ["`ga`", "A cursor at every match, to edit them all at once (see `:h ga`)."],
                ["`gA`", "Select every match, for visual mode's commands on them all (see `:h gA`)."],
                ["`*`  `#`", "Search for the word under the cursor, or in visual mode for what's selected, "
                    + "as it is (not as a regex), as Neovim's do."],
                ["`" + cmdKey + "F`", "The find bar. Its matches are highlighted while it's open."],
                [isMac ? "`⌘G`  `⇧⌘G`" : "`F3`  `Shift+F3`  `Ctrl+G`  `Ctrl+Shift+G`",
                    "Next or previous find bar match."],
                [isMac ? "`⌘⌥F`" : "`Ctrl+H`", "Find and replace."],
                ["`$&`  `$1`  `\\1`", "In the find bar's replacement, with a regex: the match (`$0` and `\\0` "
                    + "too), or its first group. `$$` is a `$`, `\\n` and `\\t` a line break and a tab, and `&` "
                    + "itself, as in VS Code."],
                ["`\\u`  `\\l`  `\\U`  `\\L`", "In the find bar's replacement: uppercase or lowercase the group "
                    + "after it, its first character or all of it (`\\u$1`)."],
                [isMac ? "`⌘⌥C`  `⌘⌥W`  `⌘⌥R`" : "`Alt+C`  `Alt+W`  `Alt+R`",
                    "In the find bar: match case, whole word, regular expression."],
                [isMac ? "`⌘⌥L`" : "`Alt+L`",
                    "In the find bar: find only in the selection (or the marked lines, or else the last "
                    + "selection). On at once for one over lines, a block or marked lines."],
                ["`↑`  `↓`", "In the find bar: earlier and later finds (or replacements)."]
            ]
        },
        {
            title: "Substitute",
            tags: ["s", ":s", "substitute", "sub", "&", ":&", "&&", ":&&", "g&", ":~", "sg", "sc", "s_c", "s_r",
                "s_flags"],
            intro: "`:s/old/new/` replaces the first match on the cursor's line, as in vim, and "
                + "`:%s/old/new/g` every one in the file. As you type it, the matches are highlighted, then "
                + "the text shows what it would become, and `Esc` puts it back. In the listing a line starts "
                + "at its name, so `:%s/^/old_/` renames every entry.",
            rows: [
                ["`:%s`  `:2,5s`  `:'<,'>s`", "Every line, lines 2 to 5, or (`:` in visual mode) only what's "
                    + "selected: its characters, its block or its lines."],
                ["`old`", "A regex, as `/` takes (`(\\d+)`, not vim's `\\(\\d\\+\\)`). Case counts "
                    + "only if it has an uppercase letter. Empty, it's the last search."],
                ["`&`  `\\0`  `\\1`", "In the replacement: the match, or its first group."],
                ["`\\u`  `\\l`  `\\U`  `\\L`  `\\E`", "Uppercase or lowercase the next character, or all of "
                    + "them up to `\\E`."],
                ["`\\r`  `\\t`", "A line break (`\\n` too) or a tab. `\\&`, `\\/` and `\\\\` are themselves, "
                    + "and so is `~` (unlike vim's)."],
                ["`g`  `i`  `I`", "Flags, after the last `/`: every match on a line, not only the first; ignore "
                    + "case; don't."],
                ["`c`", "Ask about each match: `y` replaces it, `n` leaves it, `a` replaces it and all the rest, "
                    + "`l` replaces it and stops, `q` or `Esc` stops, and `Ctrl-E` and `Ctrl-Y` scroll. "
                    + "`u` undoes all it replaced."],
                ["`n`  `e`", "Only count the matches (and highlight them, as `/` would); no error if there are none."],
                ["`:s/a/b/ 3`", "A count after the flags: 3 lines from the cursor's (or the range's last) on."],
                ["`:s#/#-#`", "Any punctuation can stand for `/`."],
                ["`&`  `:&&`  `:s`", "Run the last one again on the cursor's line: `&` and `:&&` with its flags "
                    + "(as Neovim's `&`; Vim's drops them), `:s` and `:&` without."],
                ["`:s g`  `:sg`  `:&&c`", "Run it again with these flags (`&` first keeps its own). As in vim, `:s` "
                    + "can take the flags without a space: `:sg`, `:sgi`, `:sI`, `:sc`."],
                ["`:~`  `:&r`  `:sr`", "Run it again for the last search, which may be a `/` since."],
                ["`g&`", "Run it again on every line, with its flags, for the last search."]
            ]
        },
        {
            title: "Lines with a match (:g)",
            tags: [":g", "global", ":global", ":v", "vglobal", ":vglobal", ":g!", ":d", "delete", ":delete"],
            intro: "`:g/pat/` marks every line with a match of `pat` (a regex, as `/` takes it; in the listing, "
                + "from the name), so the keys for marked lines act on them all (see `:h m`): `d` deletes "
                + "them, `A.bak<Esc>` types at their ends, `@q` runs a macro on each, and `:` then `s/a/b/` "
                + "replaces in them.",
            rows: [
                ["`:v/pat/`  `:g!/pat/`", "Mark the lines without a match."],
                ["`:g/pat/cmd`", "Run a command on each line instead, from the first, as one change for `u`: "
                    + "`:g/^$/d` deletes the empty lines, `:g/x/s/a/b/g` replaces on those with an `x`, "
                    + "`:g/x/norm A;` types at their ends."],
                ["`:v/\\.rs$/d`", "Delete the lines without a match: in the listing, all but the `.rs` files."],
                ["`:5,20g/pat/`", "Only lines 5 to 20 (`:'<,'>g` the selection's, or the marked ones); "
                    + "without a range, every line."],
                ["`:g//`  `:g#a/b#`", "The last search's pattern; any punctuation can stand for `/`."],
                ["`:d`  `:3,5d`  `:d a`", "Delete the line, or lines 3 to 5, as `dd` does (into register `a`, "
                    + "or `A` to add to it). `:d 3`: 3 lines from the cursor's."]
            ],
            note: "As in vim, the command's `:s`s say nothing on a line without a match, and once it's done, "
                + "what they replaced is counted. Unlike vim's, an error stops it only on its line, as "
                + "`:norm`'s does, and `:s` with `c` can't ask in it: mark the lines, then `:s` on them."
        },
        {
            title: "Surround",
            tags: ["surround", "vim-surround", "ys", "yss", "yS", "ySS", "ds", "cs", "cS", "S", "gS", "pair",
                "pairs", "brackets", "quotes", "tag", "tags", "it", "at"],
            intro: "As vim-surround: put brackets, quotes or tags around text, or change or delete the ones "
                + "around the cursor.",
            rows: [
                ["`ys`", "Around what a motion or text object goes over: `ysiw)` makes `word` `(word)`, and "
                    + "`ys$\"` quotes up to the line's end. Blanks at its end stay out (`ysaw]`). One over "
                    + "lines (`ysip)`) gets the pair on lines of its own."],
                ["`yss`", "Around the line, after its indent (`2yss)`: two lines)."],
                ["`ds`", "Delete the pair around the cursor: `ds)`, `ds\"`, `dst` for tags, `ds2(` for the "
                    + "second one out. A bracket alone on its line goes with the line."],
                ["`cs`", "Change it: `cs\"'` makes `\"a\"` `'a'`, and `cs)]` makes `(a)` `[a]`."],
                ["`S`  `gS`", "In visual mode: around the selection, like `S)`. Lines get the pair on lines of "
                    + "its own, a level deeper (with `gS`, not deeper), and a block on each of its lines. "
                    + "`gS` puts it on lines of its own around characters too. On marked lines (`:h m`), "
                    + "around each run of them next to each other."],
                ["`yS`  `ySS`  `cS`", "As `ys`, `yss` and `cs`, with the pair on lines of its own and "
                    + "what's inside a level deeper. Inside brackets or tags, it's then reindented as `=` "
                    + "does."],
                ["`)`  `]`  `}`  `>`", "The brackets (`b`, `r`, `B` and `a` too). `(`, `[` and `{` put a space "
                    + "inside, and as what to delete or change, take the blanks inside away (so does a space "
                    + "before the key: `ds )`)."],
                ["`*`  `_`  `|`", "Any other sign goes on both sides, and as what to delete or change, is the "
                    + "nearest one on each side on the line. `s` is a space before: `csbs` makes `f(x)` `f x`."],
                ["`<`", "A tag (`t` too), typed in the status line: `ysiw<em>` makes `<em>word</em>`. `cst<` "
                    + "keeps the old tag's attributes if it ends with `Enter` rather than `>`."],
                ["`it`  `at`", "The text inside the tags around the cursor, or with them, as in vim: `dit`, `vat`."]
            ],
            note: "`.` repeats them. Unlike vim-surround's, they leave the registers alone."
        },
        {
            title: "Registers and macros",
            tags: ["registers", "register", "reg", "clipboard", "\"", "\"+", "+", "*", "\"0", "\"_", "\"-",
                "\"1", "\".", "\":", "\"/", "\"%", "\"!", "macros", "macro",
                "q", "@", "@@", "Q", "record", "recording", "yank", "paste", "p", "y", "shortcuts", "shortcut", "map",
                "mapping", "mappings"],
            rows: [
                ["`\"+`  `\"*`", "The system clipboard, e.g. `\"+yy`. Plain `y` and `p` don't use it; "
                    + (isMac ? "`⌘C` and `⌘V` do." : "`Ctrl+C` does, and `Ctrl+V` while typing or in the command line.")
                    + (web ? "" : " Files copied in " + fileManager + " paste in the listing (see `:h \"+p`).")],
                ["`\"a` … `\"z`", "Named registers, e.g. `\"ayw`. `\"A` appends to `a`."],
                ["`\"0`  `\"_`", "The last yank; the black hole (`\"_dd` changes no register)."],
                ["`\"1` … `\"9`  `\"-`", "Deleted lines, the newest in `1`; text deleted within a line. `\"1p` then "
                    + "`.` puts the one before it, and `.` again the one before that."],
                ["`\".`  `\":`  `\"/`  `\"%`", "The last insert, command and search, and the open file or dir."],
                ["`\"!`", "What the last shell command wrote (`:!` or `:_!`, not a filter): all of it, as `:_!` "
                    + "puts it, not only what the box showed. One line pastes in the line (`:!git rev-parse HEAD`, "
                    + "then `\"!p`), more as lines; `:_put !` puts it at the scratchpad's end. Nothing if it was "
                    + "more than 16 MB."],
                ["`qa` … `q`", "Record keys into register `a`. `qA` appends to it."],
                ["`@a`  `3@a`  `@@`", "Run the macro in `a`, three times, or the last one again. `u` undoes a "
                    + "whole run, and `Esc` stops a long one."],
                ["`Q`", "Run the macro recorded last, as Neovim's (Vim's starts Ex mode)."],
                ["`@a`  `Q`", "In visual mode: run the macro on each selected line in turn, from its start, as "
                    + "Neovim's do (`:'<,'>normal @a`). A line it fails on is skipped, and the lines go with its "
                    + "edits, so one that adds or deletes lines still runs on each. `@:` runs the last command."],
                ["Your keys", "Your shortcuts: keys of yours (`Space c`, `gc`, `<C-k>`, `" + (isMac ? "⌃⇧K" : "Ctrl+Shift+K")
                    + "` as `<C-K>`" + (isMac ? ", `⌘K` as `<D-k>`" : "") + ") that run keys as a "
                    + "macro does, like `:!git add %<CR>`, in normal mode, visual mode (also on marked lines: "
                    + "see `:h m`) or both. A count runs one "
                    + "that many times. They come before vim's: a shortcut on `xa` makes `x` wait for the `a`. "
                    + "Koil's own keys can't be taken, nor keys that start them or start with them (`g`, `g.x`). "
                    + "F-keys, and keys like `Esc`, `Tab` and `PageDown` with `Shift`, " + (isMac ? "`⌃` or `⌘`" : "`Ctrl`")
                    + ", are keys too (`<F12>`, `<S-Tab>`, " + (isMac ? "`<D-Esc>` for `⌘Esc`" : "`<C-Esc>`")
                    + "); in the form, `Tab`, `Esc` and `Enter` alone go through it. `:h keynames` lists "
                    + "every name."],
                ["`Space q`  `:shortcuts`", "List your shortcuts (so do " + (isMac ? "Koil > Shortcuts…" : "File > Shortcuts…")
                    + " and Settings), and under them the built-in ones, with the lock button on. Typing searches "
                    + "them, `↑` and `↓` pick one, and `Enter` or a click runs it, also one with no keys, on the "
                    + "selection if it's for visual mode. The pencil edits one, the trash deletes it (`" + cmdKey
                    + "Z` brings it back), and `" + cmdKey + "N` adds one. Dragging one moves it, as "
                    + (isMac ? "`⌥↑` and `⌥↓`" : "`Alt+↑` and `Alt+↓`") + " do the one picked: the list keeps "
                    + "your order. "
                    + "Export lists them to pick from, with that list's keys (`j` `k`, `Ctrl-D`, `Space`, `v`, `a`, `/`: "
                    + "see `:h pick`); `Enter` exports the picked ones, `Y` the one the cursor is on."]
            ]
        },
        {
            title: "Key names",
            tags: ["keynames", "keyname", "key-names", "names", "key", "notation", "key-notation", "keycodes",
                "<>", "special"],
            intro: "How keys are written where keys are run: a shortcut's (see `:h shortcuts`), `:norm`, "
                + "`koil -c 'norm …'`, and what `q` records. A key with no name is its character: `a`, `A`, "
                + "`5`, `:`, and a space for `Space`. These are all the names, written as here: `<cr>` or "
                + "`<c-a>` is no key, and types its characters.",
            rows: [
                ["`<Esc>`", "`Esc` (`Ctrl-[` is `<Esc>` too)."],
                ["`<CR>`", "`Enter`."],
                ["`<Tab>`", "`Tab`."],
                ["`<BS>`  `<Del>`", "`Backspace` and `Delete`. They take no `S-` or `C-`."],
                ["`<Left>`  `<Right>`  `<Up>`  `<Down>`", "The arrows."],
                ["`<Home>`  `<End>`  `<PageUp>`  `<PageDown>`", "The keys of those names."],
                ["`<F1>` … `<F35>`", "The F-keys, which do nothing but run a shortcut."],
                ["`<S-CR>`  `<S-Tab>`  `<S-Left>`  `<S-F5>`", "`Shift` and a key with a name (any above but "
                    + "`<BS>` and `<Del>`). `<S-CR>` is vim's `Enter` in the listing, and `<S-Tab>` the dir "
                    + "before while completing a path; the others are the key alone, unless a shortcut takes "
                    + "them. `Shift` and a character is that character: `A`, `?`."],
                ["`<C-a>` … `<C-z>`", "`Ctrl` and a letter, lowercase" + (isMac ? " (the `⌃` key, not `⌘`)" : "")
                    + ", as in `:h ctrl`. A shortcut on one comes before vim's, and before what the "
                    + "key does in a text field" + (isMac ? " (`⌃K`)" : " (`Ctrl+A`)") + "."],
                ["`<C-A>` … `<C-Z>`", "`Ctrl`, `Shift` and a letter: the uppercase letter, with no `S-`. "
                    + "It's `Ctrl` and the letter (`<C-a>`, as vim reads it) unless a shortcut takes it."],
                ["`<C-1>`  `<C-/>`  `<C-?>`", "`Ctrl` and a digit or a sign (but `>`), as `Shift` makes it: "
                    + "`<C-?>` is `Ctrl`, `Shift` and `/`. They do nothing but run a shortcut. `Ctrl-[` is "
                    + "`<Esc>`."],
                ["`<C-M-k>`  `<C-M-K>`  `<C-M-1>`", "`Ctrl`, `" + alt + "` and a letter (uppercase with "
                    + "`Shift`), digit or sign, which do nothing but run a shortcut" + (isMac ? ""
                    : " (not where they type a character, as `AltGr` does)") + ". `M-` goes after `C-`."],
                ["`<C-CR>`  `<C-Esc>`  `<C-Left>`  `<C-F5>`  `<C-S-Left>`  `<C-M-Left>`", "`Ctrl` and a key "
                    + "with a name (not `<BS>` or `<Del>`), with `" + alt + "` and `Shift` too (in that "
                    + "order: `<C-M-S-Left>`), which do nothing but run a shortcut."]
            ].concat(isMac ? [
                ["`<D-k>`  `<D-K>`  `<D-1>`  `<D-/>`", "`⌘` and a letter (uppercase with `⇧`), a digit or a "
                    + "sign (but `>`), which do nothing but run a shortcut. Not those Koil's menus take, "
                    + "like `⌘S` and `⌘C`."],
                ["`<C-D-k>`  `<M-D-k>`  `<C-M-D-K>`", "`⌘` and those with `⌃`, `⌥` or both before it (`C-`, "
                    + "`M-`, then `D-`), and `⇧` still an uppercase letter: `⌃⌘K`, `⌥⌘K`, and all four with `K`."],
                ["`<D-CR>`  `<D-Esc>`  `<D-Left>`  `<D-F5>`  `<D-S-Left>`  `<C-M-D-S-Left>`", "`⌘` and a key "
                    + "with a name, with `⇧` too (`D-` first), and `⌃` and `⌥` before it, for a shortcut as "
                    + "well."],
                ["`<D-BS>`", "`⌘⌫`: while typing, deletes to the line's start (in the listing, the name's), "
                    + "and in the command line, to its start."]
            ] : []),
            note: "`Shift` is `S-` only before a key with a name; with a character, it's in the "
                + "character (`<C-K>`, not `<C-S-k>`). `" + alt + "` alone has no name" + (isMac ? ", as it types characters" : "")
                + ": it's `M-` only with `" + (isMac ? "⌃` or `⌘" : "Ctrl")
                + "`. Nor have vim's `<Space>`, `<lt>`, `<Bar>`, `<Leader>` and `<Nop>`: write a space, `<` "
                + "and `|`. A name is always its key, so keys can't type the text of one, like `<CR>`. In "
                + "the shortcuts' form, `Tab`, `Esc` and `Enter` alone go through it, and with `Shift`"
                + (isMac ? ", `⌃` or `⌘`" : " or `Ctrl`") + " they're keys."
        },
        {
            title: "Visual block and multiple cursors",
            tags: ["block", "visualblock", "ctrl-v", "<c-v>", "cursors", "cursor", "multiple", "multi",
                "alt-click", "click", "ga", "gA", "selections"],
            rows: [
                ["`Ctrl-V`", "Visual block, also on Windows (where `Ctrl+V` pastes while typing)."],
                ["`I`  `A`  `c`", "In a block: type on every line of it at once."],
                ["`$`", "In a block: reach the end of every line."],
                ["`>`  `<`", "In a block: move what's from its left side on."],
                ["`" + altKey + "click`", "Add or remove a cursor. A plain click goes back to one."],
                ["`ga`", "A cursor at the start of every match of the last search (in visual mode, or on marked "
                    + "lines, every one in them), the matches highlighted: `/\\w+_\\w+`, `ga`, then `g~gn` toggles "
                    + "the case of each, `cgn` changes each, `~` the first letter of each."],
                ["`gA`", "A selection on every match, as `ga` then `gn` (in visual mode, or on marked lines, every "
                    + "one in them): `/\\w+_\\w+`, `gA`, then `U` raises each, `c` changes each, `S)` puts each "
                    + "in brackets."],
                ["`v`", "With more than one cursor: select at each. Motions, text objects, `o` and `gn` move "
                    + "every selection's end, and `d`, `c`, `y`, `p`, `~`, `U`, `r`, `J`, `>`, `I`, `A`, `S` "
                    + "and the like act on each. `m` and `@` take all their lines. `Esc` goes back to a cursor "
                    + "at each. `V` and `Ctrl-V` work at one cursor only."],
                ["", "Motions and edits happen at every cursor, each with its own registers. `Esc` goes "
                    + "back to one."]
            ]
        },
        {
            title: "Marked lines",
            tags: ["m", "mark", "marks", "marked", "select", "selection", "lines", "move", "gather"],
            intro: "`m` marks lines, which can be far apart, as the cursor moves as in normal mode. Then the "
                + "keys that act on a visual selection act on all of them at once, as on lines selected "
                + "with `V` if they were together. Using them unmarks them.",
            rows: [
                ["`m`  `3m`", "Mark the line (or 3 lines from it), or unmark it if it's marked. In visual mode: "
                    + "its lines."],
                ["`d`  `y`", "Delete or yank them, all in one register (`\"ay` too). `p` then puts them "
                    + "together: in the listing, mark entries in a dir, `d`, and `p` in another to move them."],
                ["`Space d`", "In the listing: permanently delete their entries, after asking (see `:h rm`)."],
                ["`!`", "In the listing: run a command on their entries (`!git add`). In a file: put them "
                    + "through it, its output where the first one was."],
                ["`I`  `A`", "Type at the start or end of each one, like `A.bak<Esc>`."],
                ["`c`  `p`  `J`", "Change them into one line, put a register in their place, or join them, "
                    + "where the first one is."],
                ["`>`  `=`  `U`  `gU`  `r`", "Indent, reindent, change case or replace characters on each "
                    + "one."],
                ["`Ctrl-A`  `g Ctrl-A`", "Add to the first number on each, or number them (see `:h ctrl`)."],
                ["`S`  `gS`", "Surround each run of them next to each other, as lines selected (`S)`: see "
                    + "`:h surround`)."],
                ["`@a`  `Q`", "Run a macro on each one in turn, from its start, as in visual mode."],
                ["`:`", "`:'<,'>` is them: `:s/a/b/` changes only them."],
                ["Your keys", "A shortcut of yours for visual mode runs its keys on them, as on a selection "
                    + "(before one for normal mode with the same keys)."],
                ["`Esc`", "Unmark them all. `gv` marks them again (also after using them)."]
            ],
            note: "Other keys work as in normal mode: `u` undoes, `i` and `o` type at the cursor."
        },
        {
            title: "Hidden text",
            tags: ["hide", "reveal", "icon", "icons", "id", "gh"],
            rows: [
                ["icons", "In the listing, each icon hides its entry's ID, which whole lines take along."],
                ["`gh`", "Show what the line's icon hides, wherever the cursor is on the line: an ID "
                    + "shows as its path (so does resting the mouse on the icon)."],
                ["", "Yanks, undo and copying keep the hidden text. Other apps get the icons."]
            ]
        },
        {
            title: "Warnings and errors",
            tags: ["warning", "warnings", "error", "errors", "diagnostics", "squiggle"],
            rows: [
                ["", "Problems get a wavy underline and a message after the line. An error (like a name "
                    + "written twice) blocks updating and applying; a warning doesn't."],
                ["`gh`", "Show the message under the cursor (or rest the mouse on it)."],
                ["`" + cmdKey + "C`", "With nothing selected, copy the error in the status line, all of it. The mouse "
                    + "selects a part of it, or of any message there, to copy."]
            ]
        },
        {
            title: "Keys starting with g",
            tags: ["g", "gg", "ge", "gE", "gj", "gk", "gI", "gJ", "g~", "gu", "gU", "g?", "rot13", "case",
                "uppercase", "lowercase", "gv"],
            rows: [
                ["`gg`", "The first line, at its first character that isn't blank (`5gg`: line 5)."],
                ["`ge`  `gE`", "Back to the end of the word before (`gE`: of the WORD, between blanks)."],
                ["`gj`  `gk`", "Down or up a row of a line that wraps (see `:h wrap`)."],
                ["`gI`", "Type at the line's very start, before its indent (in the listing, at the name)."],
                ["`gJ`", "Join the lines, adding no space between them."],
                ["`gS`", "In visual mode: put a pair on lines of its own around the selection (see `:h surround`)."],
                ["`g~`  `gu`  `gU`  `g?`", "Toggle case, lowercase, uppercase or ROT13, over a motion: "
                    + "`gUiw` uppercases a word, `gUU` the line."],
                ["`g Ctrl-A`", "In visual mode, or on marked lines: number them, 1, 2, 3 (see `:h ctrl`)."],
                ["`g=`", "Reindent by the lines around, for Python and YAML (see `:h g=`)."],
                ["`g!`", "Put lines through a shell command, like `g!ip` then `sort` (see `:h !`)."],
                ["`g/`", "Search in what a motion goes over, like `g/ip` or `g//` (see `:h g/`)."],
                ["`g&`", "Run the last `:s` again on every line (see `:h s`)."],
                ["`gv`", "Select the last visual selection again, or mark the last marked lines again."],
                ["`gn`  `gN`", "Select the next (or previous) match of the last search, or act on it after an "
                    + "operator, like `dgn` (see `:h gn`)."],
                ["`ga`", "A cursor at every match of the last search (see `:h ga`)."],
                ["`gA`", "Select every match of the last search (see `:h gA`)."],
                ["`gh`", "Show what the line's icon hides, or the message under the cursor."],
                ["`gf`  `gx`", "Open the link under the cursor in Koil, or in its default app (see `:h gf`)."],
                ["`g.`  `gi`  `gr`", "In the listing: toggle hidden files, hiding what git ignores, and "
                    + "reading the path as a regex."],
                ["`gs`", "In the listing: sort, by the key after it: `n` name, `v` natural, `e` extension, "
                    + "`s` size, `d` size on disk, `i` items inside, `m` modified, `c` created, `a` accessed "
                    + "(`gss` by size). "
                    + "Shifted, the other way round (`gsS`)."]
            ]
        },
        {
            title: "Keys starting with z",
            tags: ["z", "zz", "zt", "zb", "zl", "zh", "zL", "zH", "zs", "ze", "ZZ", "ZQ", "scroll", "sideways"],
            rows: [
                ["`zz`  `zt`  `zb`", "Scroll the cursor's line to the middle, top or bottom."],
                ["`zl`  `zh`", "Scroll sideways a column (`5zl`: five), as far as the sizes and messages "
                    + "after the lines."],
                ["`zL`  `zH`", "Scroll sideways half the view."],
                ["`zs`  `ze`", "Scroll sideways to put the cursor at the left or right edge."],
                ["`z=`  `zg`  `zw`  `zj`  `zk`", "Fix a misspelled word, save one as right or as wrong, or go to the next "
                    + "or the one before (see `:h spelling`)."],
                ["`ZZ`", "Save and quit (in the listing: apply, as `Space Space`, and quit)."],
                ["`ZQ`", "Quit without saving."],
                ["`za`  `zo`  `zc`", "In the help: fold or unfold the section the cursor is on (`za`), "
                    + "unfold it, or fold it (see `:h help`)."],
                ["`zR`  `zM`", "In the help: unfold every section, or fold them all."]
            ],
            note: "Nothing scrolls sideways while lines wrap (`:set wrap`)."
        },
        {
            title: "Keys starting with Space",
            tags: ["space", "<space>", "leader", "undolist", "undol", ":settings", ":sett"],
            intro: "Koil's own, in the listing and the path field. In a file, `Space Space` saves, `Space r`, "
                + "`Space o` and `Space O` take the file, and `Space f`, `Space F`, `Space j`, `Space q` and `Space ,` work everywhere, "
                + "`Space q` in visual mode too, as `Space d` does in the listing. Each is "
                + "a command too, which does the same wherever the keys do something (`:apply` in a file "
                + "saves), so a shortcut or `koil -c` can say what it does: `koil ~/src -c undolist`.",
            rows: [
                ["`Space Space`  `:apply`", "Apply the changes, listing them first (Settings can skip that). "
                    + "In a file: save."],
                ["`Space a`  `:conf apply`", "Apply, always listing the changes first (`:confirm apply`)."],
                ["`Space u`  `:undolist`", "Undo applies, or single changes of them, picked from all of them, "
                    + "newest first."],
                ["`Space d`  `:rm`", "Permanently delete the entry on the line, after asking (see `:h rm`)."],
                ["`Space r`  `:reveal`", "Show the entry on the line (in a file, the file) in " + fileManager + "."],
                ["`Space o`  `:open`", "Open the entry on the line (in a file, the file) in its default app."],
                ["`Space O`  `:openwith`", "Open it with an app picked from those that can, or with "
                    + "`:openwith app`, the app of that name, listed or not (see `:h openwith`)."],
                ...(web ? [] : [["`Space p`  `:preview`", "Show or hide the preview pane: what the entry on the "
                    + "line is (its text, its entries, a picture or its details), in the listing and the scratchpad (see "
                    + "`:h preview`)."]]),
                ...(isMac && !web ? [["`Space P`  `:quicklook`", "Show the entry on the line (in a file, the file) "
                    + "in Quick Look, which follows the cursor, or close it, as `Space` does (see `:h quicklook`)."]]
                    : isWindows && !web ? [["`Space P`  `:quicklook`", "Show the entry on the line (in a file, the "
                    + "file) in PowerToys' Peek, or in QuickLook, which follows the cursor, or close that, as "
                    + "`Space` does (see `:h quicklook`)."]] : []),
                ["`Space f`  `:find`", "Find files and folders by words in their names, as you type, in the "
                    + "dir that's open, or with `Space F`, in all of your home folder (see `:h find`)."],
                ["`Space j`  `:z`", "Go to a recent folder, picked from those you go to most, or with `:z "
                    + "words`, the best one that has them (see `:h recent`)."],
                ["`Space q`  `:shortcuts`", "List your shortcuts, and the built-in ones (see `:h shortcuts`)."],
                ["`Space ,`  `:settings`", "Open Settings, as `" + cmdKey + ",` does. `:settings fs=15` sets "
                    + "one (see `:h settings`)."],
                ["`Space i`  `Space I`  `Space e`", "In a browser: import files or a folder, or export (see "
                    + "`:h import`)."]
            ],
            note: "Shortcuts of yours can start with `Space` too, like `Space c`. The commands can be cut "
                + "short, as vim's: `:ap`, `:undol`, `:rev`, `:o`, `:openw`, `:fin`, `:sho`, `:sett`, `:imp`, `:exp`."
        },
        {
            title: "Ctrl keys",
            tags: ["ctrl", "control", "ctrl-a", "ctrl-x", "ctrl-e", "ctrl-y", "ctrl-d", "ctrl-u", "ctrl-f",
                "ctrl-b", "ctrl-h", "ctrl-r", "ctrl-c", "ctrl-n", "ctrl-p", "ctrl-w", "ctrl-o"],
            intro: isMac ? "The `Ctrl` key, not `⌘`."
                : "On Windows, `Ctrl+F` is Find and `Ctrl+H` Replace (but in the command line), and `Ctrl+V` "
                    + "pastes while typing or in the command line.",
            rows: [
                ["`Ctrl-D`  `Ctrl-U`", "Down or up half a page."],
                ["`Ctrl-F`  `Ctrl-B`", "Down or up a page. `Ctrl-F` in the command line opens the "
                    + "command-line window (see `:h q:`)."],
                ["`Ctrl-E`  `Ctrl-Y`", "Scroll a line down or up (a row, while lines wrap)."],
                ["`Ctrl-R`", "Redo."],
                ["`Ctrl-A`  `Ctrl-X`", "Add to or subtract from the number at or after the cursor, or in visual mode, "
                    + (isMac ? "" : "with `Shift` (`Ctrl+A` there is Select All, and `Ctrl+X` Cut), ")
                    + "or on marked lines, the first number on each line (`5 Ctrl-A` adds 5). The `-` "
                    + "in `photo-1` is a hyphen, not a minus."],
                ["`g Ctrl-A`  `g Ctrl-X`", "In visual mode, or on marked lines: number them. It adds 1 to the first "
                    + "number on the first line, 2 on the next, and so on, so a `trip_00.jpg` on each line becomes "
                    + "`trip_01.jpg`, `trip_02.jpg`, `trip_03.jpg` (`10g Ctrl-A` counts 10, 20, 30). With `gA`, it "
                    + "numbers each match."],
                ["`Ctrl-V`", "Visual block (see `:h block`)."],
                ["`Ctrl-O`", "In the help: back to where a link, like `:h block`, was clicked."],
                ["`Ctrl-C`", "Stop a macro or shell command that's running, or close the command line, "
                    + (isMac ? "or leave visual mode, " : "") + "as `Esc` does."],
                ["`Ctrl-N`  `Ctrl-P`", "While typing: complete the word from the words in the text (see "
                    + "`:h complete`). While completing a path: the next or previous dir."],
                [closesOnCtrlW ? "`Ctrl-U`" : "`Ctrl-U`  `Ctrl-W`", "In the command line: delete to the start"
                    + (closesOnCtrlW ? "." : ", or a word back.")],
                ...(closesOnCtrlW ? [["`Ctrl-W`", "Close the window, asking about unsaved changes first, as its "
                    + "close button does. `Ctrl+Shift+W` too."]] : []),
                ["`Ctrl-B`  `Ctrl-E`", "In the command line: go to the start or the end."],
                ["`Ctrl-H`", isMac ? "While typing, also in the command line: `Backspace`."
                    : "In the command line: `Backspace`."]
            ]
        },
        {
            title: "Completing words",
            tags: ["complete", "completion", "ins-completion", "compl-keyword", "i_ctrl-n", "i_ctrl-p",
                "popupmenu-keys", "popup", "words"],
            intro: "While typing, `Ctrl-N` puts in a word that starts with the one before the cursor, as vim's "
                + "keyword completion does: the nearest one after the cursor, then the ones before it, then "
                + "those of the path field (or the listing, from there) and the scratchpad. `Ctrl-P` starts "
                + "with the nearest one before the cursor. A box under the word lists them all in the order "
                + "found, the one that's in at the top, or after `Ctrl-P` the other way, the one that's in at "
                + "the bottom, as vim's. The status line says which one is in. Case counts only if the word "
                + "has an uppercase letter, as in a search. With no word before the cursor, it goes through "
                + "every word.",
            rows: [
                ["`Ctrl-N`  `Ctrl-P`", "Put in the one below or above it in the list instead, so after "
                    + "`Ctrl-P`, `Ctrl-P` goes on to the next one found. Past the bottom (or the top), what you "
                    + "wrote comes back."],
                ["`Tab`  `Shift+Tab`  `↓`  `↑`", "Pick the one below or above without putting it in, for `Enter` "
                    + "to put in, as while completing a path."],
                ["`Ctrl-Y`", "Keep the one that's in (or put in the one picked) and close the box."],
                ["`Ctrl-E`", "Put back what you wrote, and close the box."],
                ["`Backspace`", "Delete a character and list the words that start with what's left, to "
                    + "pick from."],
                ["typing", "Once one is picked without being put in (`Tab`, `↓`, `Backspace`): narrow the "
                    + "list to what you type. Otherwise, or with a space, it closes the box and types (so does "
                    + "`Tab` while there's no box: with only one word)."],
                ["`Enter`", "Put in the one picked (after `Tab`, `↓` or typing), or else close the box and "
                    + "start a new line."],
                ["", "Any other key closes the box and does what it does: `Esc` leaves insert mode with "
                    + "the word that's in. A click on a word puts it in."]
            ],
            note: "`.` types the word again, not the next one found."
        },
        {
            title: "Brackets and quotes as you type",
            tags: ["autoclose", "autopair", "closing", "close brackets"],
            intro: "While typing, `(`, `[`, `{`, `\"`, `'` and a backquote put what closes them after the "
                + "cursor, but not before a word (there they go around it), after a `\\`, or where the line "
                + "already has what closes them. A quote in a word (`don't`) or one that ends a string is only "
                + "itself, and so is `'` in Rust, plain text and Markdown. In the listing only brackets are "
                + "closed, as names have quotes of their own, and in the path field and the command line "
                + "nothing is. `:set noautopairs` turns it off (see `:h set`).",
            rows: [
                ["`)`  `]`  `}`  `\"` …", "Right before the one Koil put in: step over it, instead of typing "
                    + "another (after `Esc` too). With only line breaks between, it takes that one's place, so "
                    + "`{`, `Enter`, `a`, `Enter`, `}` has one `}`."],
                ["`Backspace`", "Between a pair just typed: delete both."],
                ["`Enter`", "Between brackets just typed: put the closing one on a line of its own, and type on "
                    + "a line between them, a level deeper (a tab, or 2, 4 or 8 spaces, as the file's are)."]
            ],
            note: "Only for what Koil put in: one that was there before is never stepped over or deleted. `.` and "
                + "macros type the keys again, and so close what they open, but `:normal!` doesn't."
        },
        {
            title: "Indents as you type",
            tags: ["indenting", "auto-indent", "smartindent", "si"],
            intro: "A line started with `Enter`, `o` or `O` has the indent of the one above it, as vim's with "
                + "`autoindent`. In code it's a level deeper after an open bracket, an `if (…)` with no `{` (for "
                + "one line), or a `:` in Python and YAML, and back where it was once the bracket closes, or after "
                + "Python's `return`. Plain text, Markdown and the scratchpad only keep the indent above. "
                + "`:set noautoindent` turns it off (see `:h set`).",
            rows: [
                ["`Backspace`", "Right after the indent: take a level of it away."],
                ["`}`  `)`  `]`", "First on the line: as deep as the line it was opened on."],
                ["`Enter`  `Esc`  `↑` …", "With nothing typed after the indent: take it away, so no line is "
                    + "left with only spaces."],
                ["`cc`  `S`", "Keep the line's indent (`0D` deletes it too)."]
            ],
            note: "`=` and `g=` indent lines already there (see `:h =`)."
        },
        {
            title: "Spelling",
            tags: ["spelling", "spell", "spellcheck", "spellchecker", "spellcode", "spellnames", "z=", "zg", "zw", "zug", "zuw",
                "zj", "zk", ":spellgood", "spellgood", "spe", ":spellwrong", "spellwrong", "spellw",
                ":spellundo", "spellundo", "spellu", ":spellwords",
                "spellwords", "spellwo", "dictionary", "]s", "[s"],
            intro: "`:set spell` (or Settings) underlines misspelled words, in English. Programming's "
                + "own (`async`, `stdout`) are right too. A name is checked by its parts: in `work_with` and "
                + "`workWith`, `work` and `with`, but not those under 4 letters. Links, paths and names "
                + "in capitals aren't checked, nor in text and comments what's between backquotes. `:set nospellcode` checks "
                + "only code's comments, and `:set spellnames` the names in the listing too.",
            rows: [
                ["`z=`", "List what the word under the cursor (or the next one on the line) could be: `Enter` "
                    + "puts one in, and `r` (Replace All) everywhere the text has that word, or the name it's in. "
                    + "`1z=` puts the first in at once."],
                ["`zj`  `zk`", "Go to the next misspelled word, or the one before (`3zj`: three on). Vim's `]s` and "
                    + "`[s`, whose `[` and `]` are Koil's."],
                ["`zg`  `:spellgood word`", "Save the word as right, in any capitals, in every window and from "
                    + "then on, unless it's right already. Of a name, only the part underlined."],
                ["`zw`  `:spellwrong word`", "Save the word under the cursor as always wrong, though it is one (`form`, "
                    + "where you mean `from`), however short. `zg` and `zw` take each other's place."],
                ["`zug`  `zuw`  `:spellundo word`", "Take either back."],
                ["`:spellgood /regex/`", "Leave what a regex matches unchecked: `:spellgood /[A-Z]+-\\d+/`. It sees "
                    + "a line at a time, and a word it matches any part of isn't checked."],
                ["`:spellwords`", "Open the file of the words and regexes saved, one a line, to edit. "
                    + "One that's always wrong has `/!` after it. `-` or `[` goes back to where you were, a file's "
                    + "unsaved changes and all."]
            ],
            note: "The commands can be short, as vim's: `:spe` (right), `:spellw` (wrong), `:spellu` (undo) and "
                + "`:spellwo` (the words). A fix in the listing renames the entry, once applied, as any other edit."
        },
        {
            title: "Other keys",
            tags: ["keys", "other", "zoom", "undo", "word", "=", "==", "g=", "g==", "indent", "reindent",
                "Y", "startofline", "sol", "nostartofline", "column"],
            rows: [
                ["`Y`", "Yank to the line's end, as `y$` (and as Neovim's), like `D` and `C`. Vim's yanks "
                    + "the line, which `yy` does. In visual mode it still yanks the lines."],
                ["`dd`  `>>`", "Keep the cursor's column, as Neovim's do, and so do `H`, `M`, `L`, "
                    + "`50%`, `:5`, `==` and visual `d`, `>` and `<` on lines. Vim's go to the line's first "
                    + "character that isn't blank, which `^` does. `gg` and `5G` go there too, as Vim's, "
                    + "and `G` to the text's last character."],
                ["`=`  `==`", "Reindent: `==` the line, `=ip` the paragraph, `gg=G` all of it, or in visual mode "
                    + "what's selected. A line in brackets (or HTML tags) goes a level deeper than the line "
                    + "they open on, and one that closes them as deep as that line. A line in none keeps its "
                    + "indent, so Python and YAML stay as they are (`g=` reindents those). A level is the "
                    + "file's: a tab, or 2, 4 or 8 spaces."],
                ["`g=`  `g==`", "Reindent by the lines around, for Python and YAML, whose blocks only indents "
                    + "show. A line goes a level deeper than one ending with `:`, `\\` or a bracket it leaves "
                    + "open (under what follows the bracket, if anything does), else as deep as the line above, "
                    + "or back at the level of a line it's in, the nearest to where it was. A block (`g=ip`, or "
                    + "lines just put) moves to where the line above it says, keeping its own levels: only "
                    + "what can't be meant changes in it, as a line a column off or one not deeper than a "
                    + "bracket above it. A docstring moves with its first line, and another string's lines "
                    + "stay."],
                [isMac ? "`⌘Z`  `⇧⌘Z`" : "`Ctrl+Z`  `Ctrl+Shift+Z`",
                    "Undo and redo, like `u` and `Ctrl-R`."],
                [isMac ? "`⌘+`  `⌘-`  `⌘0`" : "`Ctrl+=`  `Ctrl+-`  `Ctrl+0`",
                    "Zoom in, out, or back to the Settings size."],
                ["`" + cmdKey + ",`  `Space ,`", "Settings: font, line numbers, syntax colors, word wrap, whitespace in "
                    + "selection, theme, folders first, when applying asks, start dir, shell and more. The "
                    + "pointer on a setting's name shows what it does. `:settings` sets them too (see "
                    + "`:h settings`)."]
            ]
        },
        {
            title: "Deleting permanently",
            tags: ["rm", ":rm", "for good", "forever", "permanently"],
            intro: "Deletes you apply go to the trash, from which undoing the apply brings them back. "
                + "`Space d` deletes permanently, which frees their space at once, but nothing can undo it.",
            rows: [
                ["`Space d`  `:rm`", "In the listing: delete the entry on the line, after asking, which only `y` "
                    + "answers, not `Enter`. With a count (`3 Space d`), a selection or marked lines (see `:h m`), "
                    + "those; and `:rm` takes a range (`:2,5rm`)."],
                ["At once", "It isn't a change to apply: it's done when you say so, and your other changes stay "
                    + "pending. On a line you renamed, it deletes the file as it is on disk, which the question names. "
                    + "What isn't on disk yet, `dd` takes out of the listing."],
                ["Not yet", "If a change that isn't applied yet copies the entry, or moves something out of it, apply "
                    + "that first (`Space Space`), or it would be gone. Your home folder and whole disks it never "
                    + "deletes."],
                // In a browser it runs on the page's own thread, so nothing shows meanwhile.
                ...(web ? [] : [["`Esc`", "Stop it while it runs, which the status line says how far it is with. "
                    + "What's deleted by then is gone."]]),
                ["No trash", "Where there's none, as on a share (see `:h shares`), applying a delete asks to delete "
                    + "permanently too."]
            ]
        },
        {
            title: "Shares",
            tags: ["share", "shares", "smb", "smb://", "network", "remote", "server", "nas", "no trash"],
            intro: "A folder on another computer, on a share your system mounted (a NAS's, say), is listed "
                + "and changed as any other. What takes long there (reading it, applying) shows in the "
                + "status line, and while it's read, `Esc` stops waiting.",
            rows: [
                ["`smb://host/share`", "Typed in the path field, or after `:e`: open the share, or a path in it "
                    + "(`smb://nas/media/films`), " + (isWindows ? "as `//host/share`, which Windows connects to by "
                    + "itself (a share that wants a password is mapped first, in " + fileManager + ")."
                    : isMac ? "connecting first, as Finder's Connect to Server does (it asks for a name and "
                    + "password if the share wants them)." : "once it's mounted (on Linux, Koil can't connect).")],
                ["Deleting", "A share has no trash" + (isWindows ? ". Nor has a drive that isn't a disk in this "
                    + "computer, or whose Recycle Bin is turned off, and the bin takes nothing larger than it may "
                    + "hold, nor most paths of 260 characters or more. Koil" : ": Koil") + " asks before it deletes "
                    + "permanently, and an apply that did can't bring that back. Undoing a create there asks too."],
                ["Changes", (isMac || isWindows ? "What changes on the server shows by itself, as it does elsewhere."
                    : "What changes on the server doesn't show by itself.") + " `:e` reads the dir again."]
            ]
        },
        {
            title: "Zips",
            tags: ["zips", "archive", "archives", "unzip", "unpack", "extract", "jar"]
                .concat(web ? [] : ["zip"]),
            intro: "`Enter` on a zip (by what it has, not its name, so a `.jar` too) shows it as a folder, "
                + "without unpacking it: `Enter` goes into a folder in it, a zip in it, or a text file, and `-` "
                + "goes back up, and from its top to the listing. Documents that are zips inside, like a "
                + "`.docx`, aren't opened so.",
            rows: [
                ["`Enter`  `gf`", "Open the folder, the zip or the text file on the line."],
                ["`-`  `3-`", "One folder up (three), out of the zip from its top."],
                ["`[`", "Out of the zip at once."],
                ["`yy`  `p`", "Copy the entry on the line (or the selected ones) out of the zip: yank it, go to a "
                    + "folder, paste it there, and apply the changes. A folder comes with all it has."],
                ["`:sav ~/a.txt`", "In a file in a zip: save it there, unpacked, and open that one, which can be "
                    + "changed."],
                ...(web ? [] : [["`!`", "Run a shell command on the entry on the line (or the marked or selected "
                    + "ones), as in a folder: on a copy of it, unpacked for the command, so the zip stays as it is."],
                    ["`Space o`  `Space r`", "Open the zip itself in its default app, or show it in "
                    + fileManager + "."]])
            ],
            note: "Nothing in a zip can be changed (`E21`), nor can anything be pasted in one, so the status "
                + "line says `READ-ONLY`, as with `:set readonly` (see `:h readonly`). Moving, searching "
                + "and yanking work as ever."
        },
        {
            title: "Finding files",
            tags: ["find", ":find", "fin", ":fin", "find files", "fuzzy", "best match", "findskip", "skips", ":skips"],
            intro: "`Space f` puts words in place of the path, to find files and folders by, in the dir that's "
                + "open and all those in it. What they find shows over the listing as you type, the best first: "
                + "a name that is the word, then one that is it before its extension (`bob.txt`), one that has "
                + "it as a whole word (`my-bob`), at a word's start (`bobcat`), and anywhere. Your listing stays "
                + "as it was under them, with its edits.",
            rows: [
                ["`Space f`  `:find`", "Type the words, or go on with those there (" + (isMac ? "`⌘⌫`" : "`Esc` then `cc`")
                    + " clears them)."],
                ["`Space F`", "The same in all of your home folder, with the words already typed."],
                ["`:find words`", "List what they find at once."],
                ["`bob`", "`bob` anywhere in the name. Case is ignored, unless the word has an uppercase letter."],
                ["`koil list`", "`list` in the name, and `koil` before it, in the name or the path."],
                ["`bob/`", "Only folders."],
                ["`*.txt`", "A word with a `*` is the whole name, where the `*` is any text: `koil *.rs` finds the "
                    + "`.rs` files with `koil` in their name or path."],
                ["`-target`", "Leave out what's named `target` (all of its name; `-*test*` a part of it), and "
                    + "everything in it. `:set findskip` (and Settings) has names to leave out always, but when "
                    + "you look for them."],
                ["`:skips`", "List the names worth leaving out in the dir it looks in, to pick from: those git "
                    + "ignores, and those several folders have, by how much is in them. `y` leaves the picked ones "
                    + "out until Koil quits (`:set findskip&` goes back to those saved), and `s` adds them to those "
                    + "in Settings, whose button lists the ones of your home folder. `gsi` sorts the listing by how "
                    + "much is in each folder."],
                ["`\"my file\"`", "Quotes keep a space in a word, and make `-`, `*` and `/` plain (`\"-x\"`)."],
                ["`/bob`  `.env`", "A name that starts with `bob`; a hidden one, also while `g.` doesn't show them."],
                ["highlights", "What the words are in each name is underlined, as a list's search shows what "
                    + "it matched, as you type and once it's listed."],
                ["`Enter`  `Tab`", "List what's found, with the cursor on the best, to open, rename, delete or copy "
                    + "as in any listing (so does a click on one, with the cursor there). `Tab` there goes back to "
                    + "the words."],
                ["`Shift+Enter`", "List it, but stay in the words."],
                ["`↑`  `↓`", "The words you found by before (`k` and `j` once you aren't typing)."],
                ["`Esc`", "Stop typing, to edit the words with vim's keys. `Esc` again (or the first, with no "
                    + "words) goes back to the listing as it was."],
                ["`g-`", "From what's found: to the folder that the entry on the line is in, with the cursor on it. "
                    + "`[` comes back to what's found."],
                ["`-`  `[`", "From what's found: to the dir it looked in, or to where you were before."],
                ["`gr`", "Turn the words into the regex that finds the same, to change it in ways they can't say. "
                    + "There's no way back to words."],
                ["`gs`", "Sorts what's found by something else (`gsm`: modified last) until you list something "
                    + "else, and `gsb` by the best again."],
                ["`koil --find`", "From a terminal: `koil ~/src --find 'main *.rs'` lists what the words "
                    + "find in `~/src`, as `-c 'find main *.rs'` does (see `:h -c`)."]
            ],
            note: "What git ignores is found too, unless `gi` hides it. More than 10,000 can't be listed: the "
                + "first 300 show as you type, so write more of the name. What shows as you type is found in "
                + "what the folder had when `Space f` was pressed; `Enter` lists what it has now."
                + (isMac && !web ? " From above `~/Library`, what's in it isn't found, unless `g.` shows hidden "
                    + "entries." : "")
        },
        {
            title: "Recent folders",
            tags: ["recent", "recents", "recent folders", "open recent", "zoxide", "frecency", "jump"],
            intro: "The folders you stopped in, from every session and window: those you went to (typing "
                + "the path, `:e`, a recent folder, Open Folder), and those you did something in (as for "
                + "`[`), but not those you only passed with `Enter` or `-`, nor the home dir. They rank as "
                + "zoxide ranks them: by how often, and how lately, you were there.",
            rows: [
                ["`Space j`  `:z`", "List them, best first, from anywhere, typing a search at once, which "
                    + "finds them as `:z` does: `koil Enter` goes where `:z koil` would. `Enter` (or a "
                    + "double-click) goes to the one the cursor is on. `Esc` gives the list its keys, where `d` "
                    + "forgets it (or the picked ones; see `:h pick`), and `u` brings back what you forgot last."
                    + (web ? "" : " `y` with several picked (`Tab`) opens each in a window of its own.")],
                ["`:z koil`", "Go to the best one with `koil` in its name at once, as zoxide's `z` does. "
                    + "With more words, each is in its path after the one before, and the last in its name "
                    + "(`:z src ko`). Case counts only with an uppercase letter. Not the one you're in, so "
                    + "`:z koil` again goes to the next."],
                ["Open Recent", "In the File menu: the first ten, and More…, the list."]
            ],
            note: "One that can't be found any more is forgotten when you go to it."
        },
        {
            title: "Files in the browser",
            tags: ["web", "import", "imp", ":import", ":imp", "export", "exp", ":export", ":exp", "upload",
                "download", "zip", "storage", "trash", "emptytrash", ":emptytrash", "drop", "tabs"],
            intro: "Koil in a browser (its web version) keeps its files in the browser's storage, apart from "
                + "your computer's, until the site's data is cleared. Importing brings files in, and "
                + "exporting downloads them. These are its keys alone.",
            rows: [
                ["`Space i`  `:import`", "Bring in files from your computer, picked in the browser's list, into "
                    + "the open dir (File > Import File…). One whose name is taken there gets another, like "
                    + "`notes (2).txt`: nothing is replaced. A file alone opens."],
                ["`Space I`  `:import!`", "Bring in a folder, with all that's in it, and list it (File > Import "
                    + "Folder…)."],
                ["`Space e`  `:export`", "Download the entry on the line (in a file, the file; from the path "
                    + "field, the open dir): a file as it is, a dir as a `.zip` of it (File > Export…). "
                    + "`:export path` downloads that path, from the open dir: `:export .` is all of it."],
                ["Drop", "Files and folders dropped on the window are imported into the open dir, as `Space i`."],
                ["`:emptytrash`", "Permanently delete what's in the trash (File > Empty Trash…), which a delete, and "
                    + "undoing a create, put there. Only this frees the space they take; undoing what put "
                    + "them there can't bring them back after."]
            ],
            note: "Koil runs in one tab at a time, as each tab has a copy of the files: another tab says "
                + "so, and Use Koil Here moves it there. File > Open… types `:e ` and Save As… `:sav `, "
                + "for a path in the browser's files. `\"+p` asks the browser for the clipboard (it may "
                + "ask you first). A browser runs no other programs, so there shell commands, `Space r`, "
                + "`Space o` and `Space O` say they can't."
        },
        {
            // Last, so a key that's no topic (`:h x`) goes to vim's row
            // first (see HelpPanel.show).
            title: "Picking changes",
            tags: ["pick", "picking", "picked", "discard", "changes", "applies"],
            intro: "`Space Space`, `Space a` and `Space u` list the changes to pick from. `Space u` lists "
                + "each apply's under a heading: there the cursor is on all of an apply, until `l` goes "
                + "into it. Uppercase keys act on what the cursor is on, picked or not: hold `Shift`, and "
                + "the buttons and the question are about that. The list stays open while changes are "
                + "left.",
            rows: [
                ["`j`  `k`", "Move down or up."],
                ["`g`  `G`", "Go to the first or last line."],
                ["`Ctrl-D`  `Ctrl-U`", "Move down or up half a page; `Ctrl-F` and `Ctrl-B` (or `PageDown` and "
                    + "`PageUp`) a page. `Ctrl-E` and `Ctrl-Y` scroll a line, leaving the cursor."],
                ["`Space`  `x`", "Pick or leave out the line (with what it needs, or what needs it), as a click on it "
                    + "does."],
                ["`v`", "Select several lines; `v` or `Esc` ends it."],
                ["`a`", "Pick all, or none (searching, of the lines shown)."],
                ["`A`", "In `Space u`: pick those that can't be undone, or none, so `d` deletes them from the "
                    + "history. Not one that can be undone once those are deleted. Look through them first: "
                    + "what's on a drive or a share that isn't connected counts as gone too."],
                ["`/`", "Search: only the lines with every word typed show, as you type, like the changes "
                    + "to a file by its name. A word can also be in an apply's heading (its dir). Case counts "
                    + "only with an uppercase letter. One that starts with `\\v` is a regex, all of the rest, "
                    + "spaces too (see `:h regex`), like `\\v\\.(rs|toml)$`, and one that starts with `\\V` "
                    + "is all of the rest as it is. `Enter` or `Esc` keeps it, `Backspace` with nothing typed "
                    + "shows all of it again, and so does `Esc` in the list. Meanwhile `↑` `↓` (or `Ctrl-N` `Ctrl-P`, `Ctrl-J` "
                    + "`Ctrl-K`) move, and `Tab` picks the line and moves down (`Shift-Tab` up), but in "
                    + "`Space u`. Picked lines stay picked, shown or not."],
                ["`y`  `Y`", "Apply the picked ones (`Y`: the highlighted one); the rest stays. In `Space u`: "
                    + "undo them."],
                ["`d`  `D`", "Discard the picked ones (`D`: the highlighted one). In `Space u`: delete them "
                    + "from the history."],
                ["`u`", "Undo the listing's last edit, a discard, or an apply made here (its changes come "
                    + "back to pick)."],
                ["`l`  `h`  `Tab`", "In `Space u`: go into the apply the cursor is on, to pick single "
                    + "changes of it, and out again (`Tab` does either). One with many changes shows only "
                    + "some until then: the picked ones first, how many more it has, and how many of each "
                    + "kind."],
                ["`Enter`", "The blue button: apply, or undo."],
                ["`c`  `Esc`", "Cancel (`Esc` first ends a selection, then a search)."],
                ["`?`", "Show these keys, as the ? button does, in a window of its own, so the list stays "
                    + "open: it floats over Koil's windows until `q` or `Esc` closes it."]
            ],
            note: "`Y` and `D` ask first if the line takes others along. Quitting, `n` quits without the "
                + "changes, and there's no `d` or `u`. Every list to pick from has the keys that move, pick, "
                + "select and search, and `Y`: the shortcuts to export too (see `:h shortcuts`), `:reg`'s "
                + "registers (`y` and `Y` paste, `d` and `D` clear, `u` brings back), `Space j`'s recent folders (`y` and `Y` "
                + "go there, `d` and `D` forget, `u` brings back)" + (web ? "" : ", and `Space O`'s apps (`y` and `Y` open "
                    + "with them)") + ". Those last show no boxes until you pick one: `↵` marks the line `Enter` "
                + "and `d` take, the one the cursor is on. A click moves the cursor, a double-click takes "
                + "that line, and a click left of a line picks it. And they start with the search typed, as "
                + "a menu you type in: the cursor goes to the first line that has it, and `Enter` takes the "
                + "one it's on (their blue button shows `↵`). `Esc` with nothing typed closes them, and "
                + "`i` in the list types more of the search."
        }
    ];
}
