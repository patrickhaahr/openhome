# Browser panel guidance

The Dashboard is a house in cross-section under the real sky of Copenhagen; each room is one area. `panel.Home` holds everything, `panel.on` is the one transition function, `panel.draw` draws every frame, `surface` exports both to `../web/page.js`.

| Part | Holds |
|---|---|
| `panel.<area>` (`weather`, `travel`, `server`, ..) | one room: its state, `Ask` with the `letter` it sends, `Msg`, `needs` (what to read and how often), `hear`, `on`, `draw`. A new room is wired into `asks`, `home` and `draw`, and its API routes into `dashboard.gateway.ROUTES` |
| `panel.rest` | the house at rest: `Phase` says when photos or the Night Screen cover it and which touch only wakes it, `Slideshow` picks and preloads the photos |
| `panel.mail` | `Mail` keeps one open request per `Ask` and repeats reads, `Feed` is a read value (fresh, stale or missing), `Deed` a change on its way, `Frames` gives each picture a slot while a room wants it |
| `panel.kit` | paper, letters, buttons, sheets, charts and icons for the rooms |
| `panel.heaven`, `panel.garden`, `panel.house` | the picture: sky and light by the real sun and moon, land and season, the rooms' walls and furniture |
| `panel.pen`, `panel.type` | shapes as marks for one shader, and the width of every letter of the fonts |

- The panel touches neither the network nor the page. Its `Outbox` names the requests to send, the pictures to load and the words to speak; `page.js` acts on it and answers with a `PageWord` as JSON.
- `page.js` runs Blood's own browser host with `render.js` in place of its renderer: the household's iPad has no WebGPU. A mark's shape travels in the flags of a `TriInst` (`pen.blood`, `shaders.js`).
- While the house rests, `page.js` asks `feel_surface` about every touch and key and swallows the one that wakes it.
- Give the data of a `PageWord` named fields: a positional payload is `{"Name":{"0":..}}` in JSON.
- The address follows the room (`Room.path`), and `dashboard.PLACES` lists the addresses at which the server answers with the house. A link starts with `PageWord.Arrived`.
- The browser hides what is typed into a field whose name ends in `code` or `token` (`page.js`).
- Text gets its size from `panel.type`, because the browser measures every letter as 7 points ([anomalyco/blood#2814](https://github.com/anomalyco/blood/issues/2814)): write with `kit.say` and `kit.paragraph`.
- Every View function is compiled again for each message type, so all rooms draw a `ui.View<panel.Msg>`.
- Texts of a node are painted before its triangles; words that belong on top stand in a nested `stack`.
- Only a button's label names it for screen readers. A picture that can be pressed gets `kit.glass` over it, and a choice gets `kit.chosen_flags`.
- Blood's browser host shows screen readers the controls and nothing else. `story.blood` hands `page.js` every text and every described picture (`v.describe`); mark a layer that something covers with `v.decorative()`, and both leave it out.
- Draw a bent line with one `pen.zigzag`, `curve` or `arc`: separate lines leave beads where their round ends meet. `pen.comet` is an arc whose ink changes on the way.
- Rows do not wrap by themselves: `kit.keys` and `kit.chips` do, for buttons and for choices.
- A press goes only to the topmost control. What is dragged gets `kit.drag_area` on top, followed by `v.on_drag`; the area is no control for screen readers, so buttons beneath it or beside it do the same (`kit.slider` is the example).
- A node with `on_drag` never gets its own click from a finger or the mouse, only from the keyboard. What can be both pressed and pulled is a `kit.swipe_glass`, and its click message ends the `Swipe`.
- A press on a disabled button or on bare paper goes to whatever lies beneath. Lay `kit.backing` under the content of a paper: `Style.blocks_input` works only together with `overlay`.
- A finger that starts on a drag area scrolls the sheet when it moves up or down (`glide.js`). Name what must follow the finger in every direction in `Home.is_grasping`.
- A named spring that needs more than 4 s to settle, which 0 to 1 does with a `duration` above 2.7, silently runs in 0.25 s.
- Test a room through `panel.tests.Screen`: open the room, answer its requests, press what the page shows. It presses like a finger, and every step fails while something in a room covers another control. Nodes that fade in become controls after the first frame, and controls outside the visible part of a sheet do not exist.
- `cmds.after` cannot be cancelled, so the house has a single chain of `Tick` and works out what is due from the time. A chain that starts early, to answer a touch, gets the next pulse number, and the old chain ends at its next `Tick`.
- `ui` compiles C sources, which find headers only in the compiler's own prefix: `compiler.nix` builds that prefix for `BLOOD_CC`. The release archive lacks the scripts that host a panel, so `browser-host.nix` takes them from Blood's Git tag.
