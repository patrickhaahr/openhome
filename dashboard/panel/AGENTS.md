# Browser panel guidance

The Dashboard is a house in cross-section under the real sky of Copenhagen; each room is one area: `loft` photos, `bedroom` recovery, `study` lists, `cabinet` the binder, `gym` workouts, `post` the settings in the mailbox. `panel.Home` holds everything, `panel.on` is the one transition function, `panel.draw` draws every frame, `surface` exports both to `../web/page.js`.

| Part | Holds |
|---|---|
| `panel.<area>` (`weather`, `travel`, `server`, ..) | one room: its state, `Ask` with the `letter` it sends, `Msg`, `needs` (what to read and how often), `hear`, `on`, `draw`. A new room is wired into `asks`, `home` and `draw`, and its API routes into `dashboard.gateway.ROUTES` |
| `panel.rest` | the house at rest: `Phase` says when photos or the Night Screen cover it and which touch only wakes it, `Slideshow` picks and preloads the photos |
| `panel.mail` | `Mail` keeps one open request per `Ask` and repeats reads. `Feed` is a read value (fresh, stale or missing), `Pages` many of them by key, `Form` a draft with the change that saves it, `Deed` any other change on its way. `Frames` gives each picture a slot while a room wants it |
| `panel.kit` | paper, letters, buttons, sheets, charts and icons for the rooms |
| `panel.heaven`, `panel.garden`, `panel.house` | the picture: sky and light by the real sun and moon, land and season, the rooms' walls and furniture |
| `panel.pen`, `panel.type` | shapes as marks for one shader, and the width of every letter of the fonts |

- The panel touches neither the network nor the page. Its `Outbox` names the requests to send, the pictures to load and the words to speak; `page.js` acts on it and answers with a `PageWord` as JSON.
- `page.js` runs Blood's own browser host with `render.js` in place of its renderer, which needs WebGPU. A mark's shape travels in the flags of a `TriInst` (`pen.blood`, `marks.js`).
- The renderer uses WebGL 1 in every browser, because the digital photo frame has nothing newer (WebView of Chrome 106, 512 MB of memory, 16-bit numbers in its fragment shaders). JavaScript turns every mark into triangles: `marks.js` shapes them, `clip.js` cuts them at the clip, `mesh.js` holds them and `planes.js` puts them in order. The five shaders only mix a colour, noise and a picture, so a pixel costs little.
- That browser has no antialiasing. Each shape therefore fades from half a pixel inside its edge to half a pixel outside, and a mark says in its flags which of its edges are outer ones (`SOFT_LEFT` to `SOFT_END`). An edge without its flag looks like stairs.
- `fill_path` draws a shape as a fan around the mean of its corners. When that point lies beyond an edge, the edge moves and looks like stairs: split the shape in two.
- A picture that looks the same as the last one is not drawn at all, and triangles before the first changed layer are kept. So nothing may change while the house stands still: `sky_second` counts whole minutes for `is_calm`. `page.js` sets that where WebGL 2 is missing, as a sign of a weak machine.
- `pictures.js` shrinks a picture to at most 256 pixels a side, 512 on a sharp screen, to spare graphics memory. An address that ends in `/preview` or `#close-up` keeps the size of the screen.
- Look at a change in the frame's browser too: start Chromium 106 (it comes with Playwright 1.26) with `--disable-webgl2` at 1280 × 800 and 1024 × 600, and on Linux with `--use-gl=egl` and `MESA_GLES_VERSION_OVERRIDE=2.0`, which also takes antialiasing away. It runs much faster than the frame.
- Look at a change in WebKit too, the engine of Safari: `nix build nixpkgs#playwright-driver.components.webkit` builds one for Playwright's `executablePath` (`pw_run.sh`). The module needs WebAssembly SIMD (Safari 16.4) and WebGL.
- WebKit uses a preloaded file only for a request with the same mode, credentials and headers, so `load` in `render.js` asks in the way of the link in `site.blood`. With `crossorigin` on that link Safari downloads the module twice.
- While the house rests, `page.js` asks `feel_surface` about every touch and key and swallows the one that wakes it.
- Give the data of a `PageWord` named fields: a positional payload is `{"Name":{"0":..}}` in JSON.
- `address.blood` names the open room and its page (`/lists?tab=watch`), and `dashboard.PLACES` lists the addresses at which the server answers with the house. A link starts with `PageWord.Arrived`.
- After a change, `mail.renew` what it touched: that also drops the answer of a read already on its way, which would bring the old state back. A `POST` that only asks is `is_quiet`, or it keeps the house awake like a change.
- What this browser remembers is a `Keepsake`: the person, the currency and the light. It stays readable in `localStorage`, so nothing private belongs in it.
- The browser hides what is typed into a field whose name ends in `code` or `token` (`page.js`).
- Give `kit.field` the message that the return key sends, `saving.lets(msg)`: the one of the form's strong button, with the same ability (`ability.when(is_whole)`). A touched keyboard closes after it.
- Text gets its size from `panel.type`, because the browser measures every letter as 7 points ([anomalyco/blood#2814](https://github.com/anomalyco/blood/issues/2814)): write with `kit.say`, which cuts a line that is too long, and with `kit.paragraph` for whatever must be read in full. `Letters.fitting` makes a line smaller before it is cut.
- A phone shows the same rooms. Ask `kit.is_slim(width)` inside a sheet and `Stage.is_narrow` around the house, and look at 390 × 844 and 360 × 640 after a change.
- Words over the sky change their ink with the dusk (`heaven.ink_over_sky`), and `heaven/veil.blood` lays shade or mist behind them until they can be read. `veil_tests.blood` proves it for every hour, so keep `Stage.words` as large as the words are.
- Every View function is compiled again for each message type, so all rooms draw a `ui.View<panel.Msg>`.
- Texts of a node are painted before its triangles; words that belong on top stand in a nested `stack`.
- Only a button's label names it for screen readers. A picture that can be pressed gets `kit.glass` over it, and a choice gets `kit.chosen_flags`.
- Blood's browser host shows screen readers the controls and nothing else. `story.blood` hands `page.js` every text and every described picture (`v.describe`); mark a layer that something covers with `v.decorative()`, and both leave it out. `v.describe`, `v.describe_dialog` and `v.on_click` belong to the node that was closed last, so they stand after its brace.
- The host also lets Tab reach only what is on the screen and keeps the arrow keys. `page.js` asks `key_surface` first, and `reach.blood` walks through every control of a room and scrolls its sheet along.
- Draw a bent line with one `pen.zigzag`, `curve` or `arc`: separate lines leave beads where their round ends meet. `pen.comet` is an arc whose ink changes on the way.
- Rows do not wrap by themselves: `kit.keys` and `kit.chips` do, for buttons and for choices.
- Tabs are a `kit.pages`, whose open page fades in; without tabs, or below a choice of a period or a reader, it is a `kit.page` named after the choice. A test presses what such a page holds only after `screen.pass`. Pictures are drawn with `kit.hang` or `kit.picture`, which let them develop over their blank, and `draw` keeps drawing until they have.
- A canvas may use a picture of another site only when that site allows it (`Access-Control-Allow-Origin`). TMDB and OpenStreetMap do, Hardcover and Metron do not, so covers of books come through `/cover-image` on our server (`dashboard.reading.cover_address`). `pictures.js` shrinks covers and wishes before they reach the graphics card.
- What waits for an answer dims slowly (`Ability.light`), so a quick one does not make the room blink. A round plus beside the people adds something (`People.draw_adding`).
- A press goes only to the topmost control. What is dragged gets `kit.drag_area` on top, followed by `v.on_drag`; the area is no control for screen readers, so buttons beneath it or beside it do the same (`kit.slider` is the example).
- A node with `on_drag` never gets its own click from a finger or the mouse, only from the keyboard. What can be both pressed and pulled is a `kit.swipe_glass`, and its click message ends the `Swipe`.
- A press on a disabled button or on bare paper goes to whatever lies beneath. Lay `kit.backing` under the content of a paper: `Style.blocks_input` works only together with `overlay`.
- A finger that starts on a drag area scrolls the sheet when it moves up or down (`glide.js`). Name what must follow the finger in every direction in `Home.is_grasping`.
- A named spring that needs more than 4 s to settle, which 0 to 1 does with a `duration` above 2.7, silently runs in 0.25 s.
- Test a room through `panel.tests.Screen`: open the room, answer its requests, press what the page shows. It presses like a finger, and every step fails while something in a room covers another control. Nodes that fade in become controls after the first frame, and controls outside the visible part of a sheet do not exist.
- `cmds.after` cannot be cancelled, so the house has a single chain of `Tick` and works out what is due from the time. A chain that starts early, to answer a touch, gets the next pulse number, and the old chain ends at its next `Tick`.
- `ui` compiles C sources, which find headers only in the compiler's own prefix: `compiler.nix` builds that prefix for `BLOOD_CC`. The release archive lacks the scripts that host a panel, so `browser-host.nix` takes them from Blood's Git tag.
