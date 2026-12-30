# Eloram — notes for AI assistants

ARAM: Mayhem in a browser tab: five against five on one lane, random champions, augments as you
level. Rust server, Bevy 0.19 client compiled to wasm, WebTransport (QUIC) between them. Built on
Before Colony's patterns (`AnthonE/Before-Colony`) and listed on the Elo Pros store.

- `docs/NETCODE.md` is the netcode of record: what League does (from Riot's posts), what we took
  from Before Colony, Gates and Quake Golf, what we turned down. Read it before changing the wire,
  replication, vision or the record.
- `docs/DESIGN.md` is the mode: the rules at League's numbers, in our own names.
- `docs/ROADMAP.md` is the phases.
- `docs/ART.md` is the plan for the map's look: light, floor, edges, structures, the assets and their licences.
- `docs/CHAMPIONS.md` is the plan for the champions' models and animation: what Riot says makes a champion
  read, the assets, the pipeline, the pose.
- `docs/FX.md` is the plan for effects and sound: what Riot says makes them read, the wire they need, the
  runtime, the look table, the mix.

## Commands

- `scripts/ci.sh`: everything CI runs (`EL_E2E=1` adds the browser tests: `match`, `menu` and
  `hitches` among them).
- `cargo test --workspace --release`: all native tests (el-client is empty natively without its
  `desktop` feature; release because the simulation-heavy tests are slow unoptimised).
- `cargo clippy --workspace --all-targets -- -D warnings`, and for the client
  `cargo clippy -p el-client --target wasm32-unknown-unknown [--features webgpu] -- -D warnings`.
- The desktop client: `cargo run -p el-client --features desktop --release --bin eloram -- --http
  http://127.0.0.1:8080` against a local server (`--help` lists the rest: `--server host:port`,
  `--queue`, `--practice`, `--watch`, `--status`/`--inbox`/`--screenshot` for tests). Linux needs
  `libudev-dev libwayland-dev libasound2-dev libxkbcommon-dev` to build and `libxkbcommon-x11-0` and a
  Vulkan driver to run (headless: `xvfb-run` with `mesa-vulkan-drivers`). The same client as the
  browser's: the browser-only halves are `web.rs` files beside `native.rs` ones (`platform/`,
  `transport/`, `net/`, `config/`, `audio/`). **Never build `-p el-client --features desktop` in one
  cargo run with el-server or el-bot**: they turn on `el-sim/deterministic` (glam's scalar maths),
  which Bevy's glam won't build with; the prediction needs neither (`glam::Vec2` only, the other glam
  types banned in `clippy.toml`; `cargo test -p el-sim --release --test determinism` holds the
  goldens without it). It reaches the Elo launcher through `crates/el-launcher` (the platform's
  `elo_overlay.rs`, vendored byte for byte: `scripts/elo-drift.sh <scry-forge>` checks it and the
  copied test vectors).
- `scripts/build-web.sh [webgl2] [webgpu]`: the browser build into `web/dist/` (needs
  wasm-bindgen-cli 0.2.128); both modules by default, each checked for the backend it binds, and
  `web/dist/build.json` naming them. The page takes WebGPU where the browser has an adapter, and
  goes back to WebGL2 once (remembered for that build) if the WebGPU client fails before its first
  frame, or on a render error at any time (a reload takes the seat back); `?gfx=` forces one. The
  WebGPU build's high tier adds HDR and bloom (not for WebGL2) and a sharper shadow map
  (`look.rs`). A pipeline gets 16 sampled textures a stage on WebGPU too: the ground's material
  is near it, and anything that adds view textures (prepasses: SSAO, TAA) takes it over.
- `scripts/dev.sh`: the page built and a server to play on at http://127.0.0.1:8080, the server's
  bots in the other nine seats after 3 s (`EL_FILL`), then 20 s of champion select (`--select-secs`;
  it ends sooner once everyone seated is ready, and agents are ready at once). The server alone:
  `cargo run -p el-server --release -- --fill-after 3` (`--mode echo` is the transport smoke test).
- `scripts/e2e.sh spike|match|menu|backdrop|watch|login|art|recover|fx|faces|draws|hitches|ui [webgl2]`: Playwright against a real server
  (a plain load opens the main menu, so the suites that play go in with `&queue=1`; `menu`: the
  menu's pages, RANKED refused on a server without Elo Pros, PLAY into champion select, LEAVE MATCH
  back to the menu and a reload staying there; `match`: queue, champion select (a reroll, the bench, ready), the headliner, augment, shop,
  Blink, a walk predicted exactly, the fog; and `?keys=wasd`'s keys walking the champion, the
  first match's strip, and Esc's menu holding the keys, its pages, a layout chosen there; `watch`:
  an agent's match watched live a minute behind from a checkpoint, then replayed; `recover`: the
  server SIGKILLed mid-match and started again, the page back in its seat; `login`: a stub wallet
  signing through `el-auth`'s `sign` example, `/online.json`, the resume token; `art`: the camera over each place on the map, the fog's darkness off (`{t:"camera"}`,
  `{t:"fog"}`); `hitches`: a match played through select, casts, the lane and the first wave,
  and nothing built once it's in view (`pipelines_late` 0, each one named with its frame);
  `draws`: WebGL2's draw calls a frame on each tier, by shader program and mesh
  (`e2e/artifacts/draws-<tier>.json`); `fx`: practice, every ability of every champion cast at a dummy, drawn and heard
  as the player's own, held on its missile in flight and on what lands (`EL_FX_CATCH=0` skips
  those), and a contact sheet a champion (`EL_FX_FROM=10 EL_FX_CHAMPIONS=20` for
  the last ten: about six minutes each); screenshots in `e2e/artifacts/`). The `webgpu` project (`scripts/e2e.sh art
  webgpu`) is headless WebGPU on SwiftShader's Vulkan. `scripts/e2e.sh` serves the `web/dist/` already
  built: rebuild it first. A test or the console drives the champion through `window.__elInbox`
  (`{t:"move",x,y}`, `cast`, `buy`, `use`, `pick`, `level`, `champ_reroll`, `champ_swap`, `ready`, `aim`, `drop_link`,
  `ping`, `surrender`, `practice_champ`, `queue`, `leave`, `time` (the picture's clock slowed or stopped, to catch a burst), `catch` (the picture held on the next
  missile at a fraction of its flight, or the next cue of a part at an age: `fx_caught_what`)...:
  `el-client/src/dev_hooks.rs`) and reads `window.__el`. Headless Chromium draws with
  SwiftShader at about a frame a second: its pictures are right, its frame rates mean nothing.
- The map's art (`docs/ART.md`): `web/assets/` ships as it is (`scripts/build-web.sh` copies it);
  `art/tools/textures.py`, `sprites.py` and `models.sh` rebuild it from the CC0 sets and Meshy's
  outputs (`art/meshy.json`, `art/tools/meshy.py fetch`). Every shipped file has a line in
  `art/LICENSES.md`. `?quality=low` (the default without a GPU, so in headless Chromium too) drops
  HDR, bloom, shadows, multisampling and the braziers' lights, and reads the ground from a few
  textures; `scripts/e2e.sh art` asks for `high`.
- The champions (`docs/CHAMPIONS.md`): `web/assets/models/champions/` ships as it is, and the
  minions' `web/assets/models/minions/` (each with its `<name>.dusk.jpg`);
  `art/tools/meshy.py champions|minions|animations|props` makes Meshy's tasks (ids kept in
  `art/meshy.json` as they're made: one writer at a time; `minions --previews` stops at the meshes,
  to look at before paying for the rest) and `fetch <dir>` gets them; `npm ci --prefix art/tools`
  then `node art/tools/champions.mjs <dir> [name]` retargets the clips, hangs the props
  (`art/champions.json`) and writes the models, champions and minions. `el_client_core::pose` is
  the clip table and each champion's kit; when it changes, `cargo test -p el-client-core pose --
  --ignored write_clips` rewrites `art/clips.json` (a test fails while it's stale, and another
  checks every model carries its kit's clips, and each minion's). `window.__el` has `champion_models` and `champion_poses`
  (`seat:clip,...`), `minion_models`, `minions_drawn` and `minion_clips` (`clip:count,...`).
- The motion (`docs/CHAMPIONS.md`, "The motion"): `el_client_core::pose` shapes a strike's timing
  (eased in, held, followed through), alternates two attacks, runs the legs under a cast and lays a
  flinch over the upper body; `el_client_core::motion` turns, leans, recoils and squashes the
  figure (`Feel::GAME`, its knobs); `el-client/src/figure.rs` plays both (each clip twice in a
  model's graph, the upper body and the legs apart: Bevy's masks) and finds the sockets (hands,
  toes, `<prop>.tip`), `trails.rs` draws a swing's arc and a casting hand's light. The second clips
  are Quaternius's CC0 library: `python3 -I art/tools/ual.py` fetches it into `art/cache/ual/`,
  `node art/tools/champions.mjs --ual [name]` retargets `art/champions.json`'s `ual` clips onto the
  models already made (`art/tools/retarget.mjs`) and prints their strikes, `--sheet <glb> <png>`
  draws a model's clips as stick figures. `window.__el` has `champion_stance` (the own champion's
  standing clip), `champion_hits`, `champion_steps`, `champion_strikes`, `swing_arcs`,
  `hands_glowing` and `audio_steps`.
- The anim stage (`docs/CHAMPIONS.md`, "The stage"): `scripts/anim.sh <champion>-<act>…` (`list
  [filter]`: `vire-attack`, `seren-r`, `nimra-walkcast`, `gorum-turn`...; `knobs`) shoots one
  champion doing one thing in profile over a dark card and three-quarters over a light one, on the
  fx stage's clock, into `e2e/artifacts/anim/<name>/{strip.png,numbers.json,diff.png}` with the fx
  stage's shooter (`--knobs 'snap=0.4;hold_melee=0.1'` retunes the motion without a rebuild;
  `--steps`, `--frames`, `--span`, `--no-build`, `EL_ANIM_DIST=dir`). The page is
  `?animstage=<name>` (`el-client/src/animstage.rs`; `el_client_core::anim` is the catalogue and
  the scripts). The loop as a skill: `.claude/skills/anim/SKILL.md` and
  `.claude/agents/anim-judge.md`.
- The effects and sounds (`docs/FX.md`): `el_client_core::fx` decides (the sound table, a look a
  source, the director's cues, the mixer, the announcer, the champions' voices), `el-client/src/fx.rs`
  draws and `audio/` plays (Web Audio in the browser, `el_client_core::fx::out`'s desk on the desktop:
  six buses, `sound::Bus::ALL`'s order); a match watched is told to them by `el_client_core::spectator`.
  `python3 -I art/tools/sounds.py [--only prefix,...]` remakes `web/assets/audio/` from `manifest.json`
  (written by `cargo test -p el-client-core fx::sound -- --ignored write_manifest` when the table, the
  announcer's words or a champion's script changes) and Kenney's CC0 packs, kept in
  `art/vendor/kenney/` (pinned by hash; Impact Sounds isn't there yet, so the 40 sounds made from it
  are reported not made and left as they are); a rebuild reproduces the shipped files byte for byte.
  The music's files are optional, dropped in by name.
- The voices (`docs/FX.md`, "The voices, and the rewards"): the announcer (`fx::voice`: every line
  aimed from the viewer's side, its words in `says`, shown on the banner `hud_banner.rs` as it's said)
  and the champions (`fx::vo`: each champion's script and casting note, Riot's moments and throttles,
  who hears what; the director gives it each moment). The files are placeholders from
  `art/tools/voices.py` (Piper text-to-speech, a speaker and processing a champion; needs
  `pip install piper-tts` and `faster-whisper` for `--listen`, which scores each line by a speech
  recogniser); a recording dropped in under the same name replaces one and is never written over
  (`art/voices.lock.json`). `window.__el` has `vo_lines`, `vo_missing`, `vo_dropped`, `vo_last`,
  `vo_talking`, `banner` and `banner_shown`.
  `window.__el` has `fx_cues`, `fx_own_casts`, `fx_bursts`, `fx_bursts_stolen` (a burst's slot taken
  from one still burning: the pools are big enough while it's 0), `fx_missiles`, `fx_zones`, `champion_casts`,
  `minion_flashes`, `wheels_turning` and `audio_*`; the inbox takes `{t:"volume",bus,v}` and
  `{t:"mute",on}`.
- The fx stage (`docs/FX.md`, step 7): `scripts/fx.sh <name>…` (`list [filter]` names everything it
  can fire: `orrin-q-impact`, `liora-r-blast`, `vessa-w-missile`, `death-turret`...) builds the page and shoots one
  effect alone in front of a dark and a light card on a clock stepped 1/60 s a frame, into
  `e2e/artifacts/fx/<name>/{strip.png,numbers.json,diff.png}` (`e2e/fxstrip.mjs`, vendored from
  Gates; `--no-build` keeps the page, `--knobs 'impact.star=1.5;size=0.8'` retunes a recipe without a
  rebuild (`knobs` lists them), `--seed`, `--frames`, `--span`, `--side enemy`, `--size`, `--low`;
  `EL_FX_DIST=dir` serves a copy of the page, so a long batch keeps shooting while `web/dist` is
  rebuilt). The loop as a skill: `.claude/skills/fx/SKILL.md` (the brief, the stage, the numbers,
  the judging list) and `.claude/agents/fx-judge.md` (a read of a strip not anchored on whoever
  tuned it), after Gates' and oneshot's.
  The page is `?fxstage=<name>` (`el-client/src/stage.rs`; `el_client_core::fx::stage` is the
  catalogue, the clock and the knobs). The flipbook sheet the puffs, fireballs and flashes play is
  `web/assets/fx/cloud_{a,b}.png`, remade by `python3 -I art/tools/flipbooks.py` (`--preview DIR`
  writes it lit, to look at); a test holds its cut to the baker's and the shader's.
- The HUD (`docs/DESIGN.md`, "The HUD"): `hud.rs`, `hud_death.rs` (the grey, the recap), `hud_target.rs`
  (the target frame), `hud_shop.rs` (the shop: the grid, the pane, BUY), `portrait.rs` (the live portraits), `hud_select.rs` (champion select's screen),
  `hud_lobby.rs` (the connecting, lobby and queue card, and a match's end with Play again); the icons are painted by
  `el_client_core::icons`. `window.__el` has `portrait`, `ally_portraits`, `death_screen` and
  `recap_lines`.
- The faces (`el-client/src/faces.rs`): a picture a champion, `web/assets/portraits/<name>.jpg`,
  shown where a champion is named with no model to draw live (champion select's rows, card and
  bench, the scoreboard, the target frame), over the badge's initials. They're the live
  portrait's own picture (`portrait.rs`: the camera follows the head's bone, whatever the
  stance): `scripts/e2e.sh faces` (rebuild `web/dist` first) practises as each champion, asks for
  a sitting (`{t:"face",on:true}`) and writes the files (`EL_FACES=kesh,mira` for a few). Take
  them again when a champion's model changes.
- The UI's look (`docs/DESIGN.md`, "The look of the UI"): `el-client/src/skin.rs` is the palette
  (slate, bronze, ember), the two faces (Cinzel for titles, Roboto Condensed for the rest:
  `crates/el-client/fonts/`, each with its licence, `NOTICE`) and the four UI shaders: `Plate`
  (`shaders/plate.wgsl`: a panel, a frame, a finish over a control's own colours, and its
  dressings: `Make`'s `inlay`, `veins`, `head`, `gem`, `band`, `runner`, `prism`; the styles are
  fixed handles in `skin::plates`, so a bundle names one with no resource in hand), `Rule`
  (`shaders/rule.wgsl`: the line that parts a panel, `skin::rule`), `Gauge`
  (`shaders/gauge.wgsl`: health and mana, told again only when a value moves) and `Sparks`
  (`shaders/sparks.wgsl`: the menu's embers). A UI material doesn't batch: a plate goes where it
  replaces a panel's shadow, border and gradient, a finish where the control's colours are
  written by a system, and what can be painted into a picture is (`hud::icon_image`'s set-in).
  Their pipelines are built from the first frame (`skin::warm`'s specks), so `hitches` stays at 0.
  `scripts/e2e.sh ui` shoots every screen into `e2e/artifacts/ui-<project>-<name>.png`
  (`EL_UI_SIZE=1280x720`, `EL_UI_ONLY=menu|hud`, `EL_UI_QUALITY=high`); `{t:"tiers",on}` draws the
  augment cards one a tier for its picture.
- The main menu (`el-client/src/front/`, its words and decisions in `el_client_core::front`;
  `docs/DESIGN.md`, "The menu"): PLAY (NORMAL, RANKED), PRACTICE, WATCH, FRIENDS, NEWS, STORE,
  PROFILE, OPTIONS, QUIT (desktop). Up on a plain load; `?queue=1`, `?practice=1` and `?watch=` go
  past it. One window camera at a time: while it's up its `Camera2d` draws and the match's camera
  is off. The inbox takes `{t:"front",open,nav}`, `{t:"play",mode}` and `{t:"back_to_menu"}`;
  `window.__el` has `front`, `front_nav`, `front_mode`, `front_status`, `play_label`, `identity`,
  `practice_available`, `ranked_available`, `ranked_state`, `watch_rows`, `party_size`,
  `party_leader`, `party_asks`, `friends_state`, `friends_count`, `profile_state`, `report_open` and
  `report_line`. The server tells the page who it is and what it holds after the Welcome
  (`ToClient::About`). FRIENDS and PROFILE read Elo Pros (`front/elo.rs`;
  `el_client_core::elopros`, tested against the platform's vectors in
  `el-client-core/tests/testdata/`, which `scripts/elo-drift.sh` checks). Parties are the server's
  (`el-server/src/party.rs`; inbox `{t:"party",op,player,leader}`). REPORT A BUG (F8,
  `front/report.rs`) posts to `elopros.com/api/bugs`; `EL_BUGS_URL` points the desktop at a stub and
  `{t:"report",title,text}` files one (tests never file a real one). `{t:"hud",on:false}` hides
  the HUD and the units' rings and bars: `scripts/e2e.sh backdrop` shoots the menu's backdrop with
  it, and `python3 -I art/tools/menu_backdrop.py` makes `web/assets/menu/causeway.jpg`.
- The Esc menu (Esc, or the button at the top left: `menu.rs`; `docs/DESIGN.md`, "Controls"): Controls,
  Graphics, Sound, in the game's own UI (not the page's: the desktop build has it too). Settings are
  `config::Prefs` (the layout, the indicators, the tier now and at the next load, the first
  match's strip seen), kept by `config::remember` in the same `localStorage` keys `web/loader.js`
  reads for `?keys=`, `?indicators=`, `?camera=` and `?quality=`; the camera's lock is the rig's,
  the volumes `audio.rs`'s. The keys are `el_client_core::controls` (the menu's page, the HUD's key
  over each ability, `hud_first.rs`'s strip, and the keys `input.rs` casts with). The inbox takes
  `{t:"menu",open,tab}`, `{t:"setting",key,value}` and `{t:"taught"}`; `window.__el` has
  `menu_open`, `menu_tab`, `indicators`, `quality`, `quality_next` and `first_strip`. `art` and
  `draws` set `localStorage["el.taught"]` first, so the strip isn't in their pictures and counts.
- The frame-rate bench (`el-client/src/bench.rs`): `?bench=1` on a server started with
  `--practice` (`scripts/dev.sh --practice`) runs a practice match through eight phases of eight
  seconds (the camera over the map's places, a fight at the dummies with every ability cast on a
  loop, close and wide) and sums up each one's frame times: `window.__el.bench` as it runs, the
  menu's Graphics page (Esc), and `window.__elBench` (JSON, also in the console) at the end;
  `&quality=low` and `&gfx=webgl2` for the other tier and API. Headless Chromium's numbers mean
  nothing: this is for a real GPU. Each phase has its CPU's too (`cpu_p50_ms`, `cpu_p99_ms`,
  `cpu_parts_ms`).
- The frame's parts (`el-client/src/frame.rs`): a mark at each boundary of Bevy's frame, main
  world and render world (`pre`, `update`, `post`, `last`, `extract`, `prepare`, `pipelines`,
  `draw`, `cleanup`), the wasm's own work a frame, which headless Chromium measures as well as a
  real browser (only its rasterising is in software); spikes (over 16.7 ms) and hitches (over 50)
  counted in a match, by the part that took most. And what's built once a match is in view:
  pipelines (named, with the match's frame), textures, meshes. `window.__el` has `cpu_p50`,
  `cpu_p99`, `cpu_parts`, `cpu_spikes`, `cpu_spike_parts`, `cpu_hitches`, `pipelines`,
  `pipelines_late`, `pipelines_late_what`, `pipelines_late_ms`, `images_late`, `meshes_late`.
  `warm.rs` draws what a match will before it (the effects' pools, each model with the match's
  materials, in the main view and the portrait's, and whatever isn't in view yet), out of sight
  (`?warm=0` doesn't, to compare: `EL_HITCH_WARM=0 scripts/e2e.sh hitches`); a new material,
  mesh layout or view a match draws needs its piece there, or `hitches` names it
  (`EL_HITCH_QUALITY=high` for the high tier's).
- Practice (`el_sim::practice`, `docs/FX.md` step 4): `el-server --practice` holds practice
  matches, which the page asks for on `?practice=1` (`&champ=<number>`; `{t:"practice_champ",
  champ}` again as another): seat 0 the player's at the top level with every rank, nothing on
  cooldown, nine dummies at the Causeway's middle that stand, walk or are shielded and never die
  or fight, no minions. Its record says so in a frame after the header, so it replays; nothing
  in it runs in a match that isn't practice (the golden hashes hold).
- A champion's passive is data in its `ChampDef` (`el_sim::content::passives`: what it waits for, its
  ops), run by `el_sim::passive`; `cargo test -p el-sim --release --test passives` plays each one.
  Its tooltip, icon and HUD slot read the same table (`tips::passive_tip`, slot `tips::PASSIVE`);
  `window.__el` has `passive`, `passive_lit`, `passive_full` and `passive_count`.
- `cargo test -p el-sim --test map -- --ignored --nocapture` prints the Causeway as text.
- Paths are on the navigation mesh (`el_sim::nav`: the walkable cells merged into rectangles, A*
  over them, the funnel through their portals; minions march by a flow over it). Minions are in a
  champion's way: it walks round them (`champ::round_minions`, and `champ::detour` round a clump).
  `--test walk` holds a click anywhere walked to, marching minions never standing still, and a
  champion round a line and a clump of minions, never into one.
- `cargo run -p el-sim --release --example headless -- [seed]`: ten bots play a whole match, minute
  by minute; `cargo bench -p el-sim --bench match_tick`: a match's ticks, p50/p99 and by phase.
- `cargo test -p el-match --release --test netcode -- --nocapture`: a shard and clients over a
  100 ms, 5%-loss link in virtual time, prediction error by cause; `--test vision_leak` the fog
  oracle, `--test no_alloc_match` the shard's tick, `--test switch` a seat moved straight from one
  match to the next (nothing of the last taken for it). `cargo bench -p el-match --bench shard
  [-- matches minutes]`: a shard of matches, every seat replicated, p50/p99 and matches a core.
- `cargo run -p el-bot --release --bin el-swarm -- --bots 20 --secs 30` against a running server
  (`--fill-after 3` makes matches fast): agents over WebTransport, then the server's `/status`.
- Records: `el-server --records dir` writes each match's (`el_sim::record`) as it's played
  (`{id}.elr.part`, `{id}.elr` once finished); `cargo run -p el-replay --release -- verify dir/`
  re-steps them against their hashes (and each `{id}.ck` to the same end), `dump x.elr` prints one.
  `/records.json` lists a server's; the page watches one with `?watch=<id>` (a minute behind, from
  the last verified checkpoint) or `?replay=<url>`. Anything that changes what a match does with the
  same inputs bumps `el_sim::record::CONTENT_VERSION`; a field added to `Match` (or anything in it)
  must go in `el_sim::snapshot` (it won't compile until it does) and bumps `snapshot::VERSION`.
- Checkpoints, the referee and crash recovery (`docs/NETCODE.md`, "The record"): the shard writes
  each match's checkpoint (`el_sim::snapshot`) every `--checkpoint-secs` (60); the referee on each
  recorder thread (`el-server/src/referee.rs`, off with `--no-referee`) re-steps every live record
  and keeps a checkpoint only once it's the same bytes, naming the unit and field when it isn't
  (`/status` `game.referee`). A server started on the same `--records` directory takes up the matches
  the last one left (killed or stopped: `el-server/src/recover.rs`), and their players rejoin with
  their tokens. `cargo test -p el-server --release --test recover` kills a real server mid-match.
- Sign-in (`el-auth`: the SIWE text both sides build, the Elo Pros launcher's `prove` text
  for `eloram`, its Solana form, and the check of an Elo Pros pass): the page signs in on `?signin=1`
  (`web/signin.js` asks how, `web/wallet.js`; a guest on the published page gets a link back), agents
  with a key (`BotConfig::key`, `el-swarm --sign-in` with throwaway test keys). A player id is
  `el_proto::auth::PlayerId`: `0x` lowercase, base58 exactly as written, or `acct_`. The server names
  `--siwe-domain` hosts (default: its own address), takes passes with `--elo-pubkey` (`/nonce` hands
  the page what one must carry), `--require-sign-in` turns guests away, and `/online.json` lists the
  signed-in players for the store's playtime. A wallet's champion-select
- The certificate (`el-server/src/net/endpoint.rs`): self-signed and pinned by hash unless
  `--cert`/`--key` name a CA-issued one; a running server reads it again on SIGHUP (the certbot
  hook's `systemctl reload`) and every hour besides, and remakes its self-signed one every ten
  days (browsers refuse a pinned one past fourteen) and on SIGHUP, so a renewal is taken up
  without a restart; `/cert-hash` follows, and a page fetches it fresh on every dial. SIGTERM
  stops the server, its matches left for the next on the same `--records`. `cargo test -p
  el-server --release --test rotate` dials before and after.
- Elo Pros from the server (`el-server/src/elopros/`, `ops/README.md` "Elo Pros"): `el-server
  --keygen <pem>` makes the server key (the row for `elo.json`'s `server_keys`); with
  `--server-key <pem>` each finished match's stats go to the store against `elo.json`'s
  definitions, kept in `{records}/elopros/outbox/` until taken, and with `--ranked --public-addr
  host:port` the RANKED queue is the store's matchmaker's (a ranked result goes to the ratings with
  its record's hash). `cargo test -p el-server --release --test elopros` runs it against a stand-in
  meter; `scripts/elo-drift.sh` holds the copied signing vectors to the platform's.
- Hosting (`ops/README.md`, after oneshot's): `ops/eloram.service` (one slot: a restart takes the
  matches up again), `ops/certbot-deploy-hook.sh` (copies a renewed chain and reloads),
  `ops/game-elopros-eloram.nginx.conf` (the HTTP side behind the box's 443, under `/eloram/`),
  `scripts/deploy-server.sh` (build, stage, install, restart, on the box). The server binds its
  own UDP socket with 8 MiB buffers asked for each way (`net::endpoint::bind_udp`, logging what
  the kernel gave) and writes a `status:` line to the journal every ten seconds that something
  moved (`el_server::status_line`).
- Wallet sign-in (`el-auth`: the SIWE text both sides build, the Elo Pros launcher's `prove` text
  for `eloram`): the page signs in on `?signin=1` (`web/wallet.js`), agents with a key
  (`BotConfig::key`, `el-swarm --sign-in` with throwaway test keys). The server names
  `--siwe-domain` hosts (default: its own address), `--require-sign-in` turns guests away, and
  `/online.json` lists the signed-in wallets for the store's playtime. A wallet's champion-select
  rerolls are banked across matches (`el-server/src/rerolls.rs`, `rerolls.json` in `--records`).
- `scripts/publish-web.sh --server host:port --http url`: the page onto the Elo Pros origin
  (`elopros.com/games/eloram/play/`), refused if the live server's `/status.json` speaks another
  protocol.
- `cargo test -p el-sim --target wasm32-unknown-unknown --release --test determinism`: the golden
  hashes on wasm32 (no `-q`: the wasm runner refuses it). Native, `cargo test --workspace` turns on
  `deterministic` (glam's scalar maths) by feature unification; alone, pass `--features deterministic`.
- Never set `RUSTFLAGS` (it would drop the `web_sys_unstable_apis` cfg from `.cargo/config.toml`).
- Don't `pkill -f el-server` from a shell whose own command line names it (it kills the shell):
  `pkill -x el-server`.

## Rules (non-negotiable)

- **The match tick does not allocate or lock** (the sim step, the input drain, replication, the
  record). Storage is sized at construction (`Box<[T]>`); `el-sim/src/storage.rs` is the only
  allocation site in the sim. `el-proto` is `no_std` with no `alloc`.
- `el-sim` and `el-match` have `clippy.toml` bans (Mutex/RwLock/String/HashMap/`vec!`/`format!`/
  `Box::new`…). Threads talk only through preallocated lock-free queues (`rtrb`, crossbeam
  `ArrayQueue`); a shard thread never wakes tokio, it `unpark()`s its egress thread.
- Proof: the `no_alloc` tests count heap operations with `el-alloc::CountingAlloc` and stay at 0.
- **Determinism**: trig through `el_sim::math` (libm); never glam `fast-math`, wasm `simd128` or
  `mul_add`. One generator from the match seed, one clock read per tick, timers as integer ticks,
  iteration in slot order. The golden hashes hold native and wasm.
- **The server decides.** Clients send commands and orders, never positions. An order carries a
  sequence number and is applied exactly once.
- **Fog is the server's, a team at a time.** A team is sent its allies and what it sees, nothing
  else. Every event has an explicit per-team rule, never a wildcard arm. The vision-leak test
  decodes every datagram and stays at zero.
- **No lag compensation.** Missiles are closed forms sent once and drawn on the predicted clock;
  targeted things lock by id; hits are judged on the server's present.
- **The record is the truth.** Replays, spectating, the referee and crash recovery are all the
  record re-stepped; anything that changes the sim and isn't in it is a bug.
- Every name is the game's own: no champion, map, item or augment name of Riot's.
- Never log signatures or resume tokens.
