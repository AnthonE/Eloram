# Roadmap

How Eloram gets from an empty repo to ARAM: Mayhem in a browser tab. Each phase ends with
`scripts/ci.sh` green and is pushed before the next starts. `NETCODE.md` is what the netcode phases
build; `DESIGN.md` is what the sim phases build.

## 0. The research, written
`NETCODE.md` (League's netcode from Riot's posts, our three netcodes beside it, what we build and
what we turned down), `DESIGN.md` (the mode at League's numbers, in our names), this file.

## 1. The workspace and the copied core
Before Colony's workspace, toolchain and lints; its counting allocator, bit writer, acks,
quantizers, storage, maths, jitter buffer, metrics, WebTransport endpoint and admission, and a Bevy
scene that says hello to the server from a browser.

## 2. The match, headless
The Causeway's navgrid, paths, motion and vision; units; the effect system; five champions, a
dozen augments, a few items; minions, turrets, the economy and the augment screens; a match from
first wave to a fallen nexus between bots. Golden hashes native and wasm over a whole match, no
allocation in a tick, a bench.

## 3. The netcode, end to end
Commands and orders, team-filtered deltas against acked baselines, missiles as events; the
client's clock, prediction and interpolation (`el-client-core`); the server's shards, egress
threads, sessions and lobby (a queue, bots in the empty seats after `--fill-after`, champions dealt
at random); agents over WebTransport (`el-bot`, `el-swarm`). A lossy-link test (prediction error,
orders applied once), the vision-leak oracle, no allocation in a shard tick, matches a core.

Measured when it landed:
- Over 100 ms RTT, ±20 ms jitter and 5% loss (`el-match/tests/netcode.rs`): walking predicted
  exactly (p99 0.00 units over about 3,400 corrections a client in two minutes), and every order
  applied once. Down 10 to 12 KB/s a client, the largest datagram 743 B; up under 2 KB/s.
- The leak oracle (`vision_leak.rs`): 0 leaks over 628,798 records and 16,110 events in five
  minutes of play; it catches an unseen unit's record, or an unseen champion's cast, the tick
  either is let through.
- A shard of 64 matches, 640 seats replicated (`cargo bench -p el-match --bench shard`), minutes
  2 to 4: a shard tick 13.9 ms at p50 and 26 ms at p99 of the 33 ms budget, a match's tick 218 µs
  at p50: 82 matches a core at p99.
- 25 agents over WebTransport on loopback (`el-swarm`): 30.1 snapshots a second each, 7.5 KB/s
  down, no stale or bad datagrams, all 2,751 orders acked, no walking correction of a unit or more,
  `hot_path_allocations` 0.

Left for later phases: the record (Phase 5, with the referee), the champion reroll and bench
(Phase 4, with the page that shows them), the agents' own team-view bots in the empty seats
(the server's bots read the match, held to what their team sees by `el_sim::bot`).

Then the wire again (protocol 3, `NETCODE.md`, "The wire"): the own champion as fields against the
state the client acked, a unit's record once and once more and again only when an ack names it
lost, baselines however old, input packets a tick rather than a frame; and what a team says, pings
and the vote to surrender, as orders with team-only events. Measured against the commit before:
- Down a client over 100 ms and 5% loss, 11.6 to 3.8 KB/s (the own champion 212 B a datagram to
  18), up 1.9 to 0.8; walking still predicted exactly, every order applied once, and what a client
  takes its team's view to be is the server's for 99.9% of the units it sees (a new check in
  `netcode.rs`, which also rides out a 3 s outage).
- The shard bench (64 matches): 9.7 to 3.2 KB/s a seat, a match's tick 136 to 127 µs at p50,
  149 to 158 matches a core at p99.
- 25 agents over WebTransport (`el-swarm`, 30 s): 1.0 KB/s down each (7.5 when this phase landed),
  no stale or bad datagrams, all 2,749 orders acked, `hot_path_allocations` 0.

## 4. The client, playable
The Bevy client: the camera, orders by mouse and keys, champions, minions, missiles drawn on the
predicted clock, fog, the HUD, the shop, the augment cards. You and nine bots in a browser.

What landed: the queue from the page (`?queue=0` stays in the lobby), League's default keys
(`DESIGN.md`, "Controls"), a camera locked on the champion or free, the Causeway drawn from the
map's own shapes, every unit slot an entity with its health bar, missiles at the own clock, area
flashes, relics, fog from the same sight windows the server uses (`el_client_core::fog`, checked
against the server's grids), and the HUD in Bevy UI: abilities with their cooldowns, health, mana,
experience, gold, items, the kill feed, a minimap, the augment cards, the shop, the scoreboard.
`scripts/dev.sh` serves it with the bots filling in; `scripts/e2e.sh match` plays one in headless
Chromium (queue, augment, shop, a skill, Blink, a walk with no correction at all, the enemy seen
only once the waves meet).

Left then, and done since: champion art (Phase 5 gave each role a figure built from primitives,
`el-client/src/models.rs`, still the stand-in while a model loads; the models came in Phase 7), WASD
bound on the page (`?keys=wasd`, League's layout), the champion select, five more champions and
cast indicators (Phase 5). Still not measured: the frame rate on a real GPU (headless Chromium here
draws in software, about a frame a second at 960×540).

## 5. Mayhem, the record, spectating, Elo Pros
The augment set across four screens, Combo Breaker, headliners, more champions. The referee,
replays and the 60 s spectator feed from the record. Wallet sign-in, `/status.json` and
`/online.json`, publishing to the store.

The record landed first: written by the shard thread without allocating, kept by a recorder thread,
served at `/records/{id}` a minute behind, re-stepped by `el-replay verify` and by the page that
watches it (`scripts/e2e.sh watch`). A match reset in place now starts every slot's generation from
0, as a new one does, so its record replays on a fresh match. The live referee, checkpoints and
crash recovery came after the effects (Phase 6, "Then the record, finished").

Then Elo Pros: wallet sign-in (`el-auth`, Before Colony's, signing the launcher's text for
`eloram`) from the page (`?signin=1`) and from agents with a key, resume tokens, `/online.json`
for the store's playtime, `proto` on `/status.json`, and `scripts/publish-web.sh` (the build onto
`elopros.com/games/eloram/play/`, `current` flipped last). Still the operator's: where the game
server runs (`--server`, `--http`, `--siwe-domain`), the store's route to the page, and the
listing.

Then Mayhem's content: twenty champions over six roles, dealt ten different a match; 41 augments,
about a third a tier, with a trigger on a cast beside the others; a headliner a match, drawn from
the seed and shown as it starts. Names that were Riot's went (items, two runes, an ability, the
summoner spells: D is Blink, F is Tag). Measured: the golden bot match (seed 11) ends at 14:00 and
seed 7's at 15:54; a match's tick 77 µs at p50 and 357 µs at p99 (`match_tick`, 26,813 ticks), as
it was with five champions (73 and 389). That p99 is over the 150 µs this plan set, as it already
was; the shard bench's 82 matches a core at p99 is the number that holds. Every augment on every
champion ticks without allocating (`no_alloc.rs`).

And ARAM's champion select, in the lobby (`el-server/src/lobby.rs`): 20 s (`--select-secs`) in which
a reroll sends your champion to your team's bench and deals you one no one holds (two a seat), a
teammate's benched champion can be taken, and a team sees only its own; the match starts on time
or once everyone seated is ready, with the picks the select ended on in the record's header.
Agents are ready at once. `scripts/e2e.sh match` rerolls, takes the dealt champion back off the
bench, and plays it.

Then the links, made hard to break (`NETCODE.md`, "Many matches a process"):
- The egress ring could misframe a seat for good: the shard committed a length and its snapshot
  separately, and the egress thread could read in between. Every snapshot that seat got after
  that was garbage, and the page froze. Each frame now goes in one commit (`write_packet`), and
  the reader takes a frame only when all of it is there; a test races a writer thread against
  the reader.
- A client that stops reading its control stream can no longer stall its session; lobby
  requests are rate-limited.
- A dropped link or a reload rejoins the same seat (an online test over WebTransport, and
  `scripts/e2e.sh match` in the browser, where the redial is back in about a second and a half).
- The page's frame: the fog is uploaded only when it changes; units, missiles, HUD bars and
  minimap dots are written only when they move (a write marks a component changed, which costs
  propagation, extraction and UI layout); flashes fade in steps; health bars are drawn opaque;
  `window.__el` is converted to JavaScript only when it is published.

## 6. Effects and sound
`FX.md` is the plan: what Riot's posts say makes League's effects and sound read, the wire they
need, particles as closed forms, Web Audio, a practice mode, a look and a sound for every ability,
and the mix. Before champion animation, which will be timed to the same windups.

The wire landed first (protocol 4): zones told as closed forms (`ZoneSpawn`, `ZoneEnd`), so a
blast that lands late can be telegraphed to whoever sees its ground; damage with its kind and
source, heals and shields with theirs, areas with theirs; flags for a buff and a haste. On the way,
two faults: `Source` codes gave champions 16 to 19 the codes of 0 to 3, and a field that follows
its owner gave away an owner hidden in brush by its pulse. The leak oracle checks the new events
(0 leaks over 14,734 events, 62 zones; the old rule for a pulse leaks twice in the same match), and
down a client is 3.7 to 3.8 KB/s, as before.

Then the runtime and the sound (`FX.md`, "What landed"): a look and a sound for every ability,
derived from what it does and its champion's family; the director's cues, with the own
champion's from the prediction; bursts as closed forms in the shader; missiles' trails,
telegraphs, fields and statuses; Web Audio with a priority ladder, ducking and stereo from where
a sound is on the screen; 226 takes made from Kenney's CC0 packs and synthesis; the announcer
and music wired for their files. In a browser match: 2,632 cues in three minutes, at most 12
sounds at once, none dropped, the walk still exact.

Then the record, finished (`NETCODE.md`, "The record"), checked against Riot's posts on determinism
and Chronobreak first: a crash recovered by re-stepping the record (Riot tried save-states of memory
and dropped them), a checkpoint only a cache of the record, and a divergence named by comparing
state, not by a checksum, since "only the first divergence really matters".
- A whole match as bytes (`el_sim::snapshot`): 156 KB (5.6 KB gzipped, as `/records/{id}/checkpoint`
  serves it), written in about 240 µs and read in 300, the same native and wasm (a golden digest on
  both), read back and stepped for minutes alike tick for tick, written and read without allocating.
  A field added to the match doesn't compile until the checkpoint has it.
- The shard writes each match's checkpoint once a minute; the referee on each recorder thread
  re-steps every live record and keeps a checkpoint only once it's the same bytes, else names the
  unit and the field. The shard bench (64 matches): p99 23.6 ms with checkpoints, 23.9 without, 90
  and 89 matches a core. The referee: about 83 µs a tick re-stepped, a match's sim again (40 agents
  in four matches: 18,012 ticks in 1.5 s, 600 hashes and 11 checkpoints, none astray).
- Spectators start from the last verified checkpoint a minute behind (`/records/{id}/checkpoint`),
  not the record's first tick; `el-replay verify` resumes each `{id}.ck` to the record's end.
- A server killed outright, or stopped, leaves each live match's record part, checkpoint and lobby
  file; the next one on the same `--records` takes them up from the last hash and the players rejoin
  with their tokens: four matches two and a half minutes in, killed with SIGKILL, were taken up by
  the next server in under half a second, 56 to 83 ms each, about 120 bytes of record lost each
  (`el-server/tests/recover.rs`, and `scripts/e2e.sh recover` under the page). The self-signed
  certificate and the resume tokens' hashes are kept beside them, and the page asks for the
  certificate's hash again on every redial. Rejoin and resume tokens are kept only as their
  keccak-256.
- A match that panics stops alone, no contest, its shard's others going on; a shard that stops
  ticking is taken as gone.

Then the effects for a match watched (`FX.md`, "What landed"): a record stepped in the page tells
what each tick did as a seat is told it, nothing in fog (`el_client_core::spectator`), and the
director, the missiles, the telegraphs and the champions' casts read it as they read a client.
A watched match had drawn no missiles and played no sound before.

## 7. The champions, drawn
`CHAMPIONS.md` is the plan: what Riot's posts say makes a champion read (its silhouette and
primary feature, animation as the game's tell timed to it, the hitbox as where the champion is),
a model each with what it holds, clips timed to the windups, the body never leaving its place.

What landed:
- Twenty champions made with Meshy (text-to-3D in an A-pose, textured, rigged), twenty-three props
  for what they hold and carry, and nineteen clips from Meshy's library made once on one rig and
  retargeted onto the others (checked against Meshy's own retarget: the same pose frame for frame).
  `art/tools/champions.mjs` puts each together: its kit's clips cut to their windows, its props on
  its bones, simplified to about six thousand triangles, packed small.
- `el_client_core::pose`: each champion's kit, and the clip, time and fade a frame from what the
  client knows; attacks strike as the windup ends, casts release as their ability does.
- `el-client/src/champions.rs`: the models fetched as the match (or champion select) deals them,
  animated in their units' places; a body lies where it fell; a hit flashes.

Measured: twenty models of 494 to 656 KiB (6.6 MiB brotli for all twenty, about 3.3 for a match's
ten), 7,000 to 9,800 triangles each with its props, nine to eleven clips. In a browser match
(`scripts/e2e.sh match`) eleven models in (the team's own and a benched one in champion select),
the own champion standing, then running, attacking and casting as the pose says, the walk still
predicted exactly, a fallen champion lying where it fell; in a replay (`watch`) all ten run.
Headless Chromium draws 0.69 to 0.74 frames a second in SwiftShader (0.77 before). Not measured: a
real GPU.

Then the minions (`CHAMPIONS.md`, "The minions"): the last primitives on the lane became models,
two rigged bodies (a foot soldier, an acolyte) and a cannon cart from Meshy, the foot soldier
again with a great hammer for the super minion; the champions' clips retargeted onto them, timed
to their windups as the champions' are; one model for both teams, Dusk's colours its own texture
and the band of what each holds its team's; a minion that falls lies a moment and sinks. On the
way, Brun's hammer turned the right way round. Measured: four models of 115 to 301 KiB, 589 KiB
as served with Dusk's textures, 2,000 to 3,000 triangles each; in a browser match twenty minions
drawn at once, walking and swinging, the walk still exact, 0.69 frames a second in SwiftShader as
before; 55 of Meshy's last 56 credits.

Then the rest of what phases 6 and 7 left: a rim of each champion's team light where it turns from
the camera (the outline Riot inks, lit instead); a minion's flash when hit, and the cart's wheels
cut out of its mesh to turn as it rolls; the kill feed of a match watched. And practice
(`FX.md`, step 4): `el-server --practice` and `?practice=1`, one seat as any champion with every
rank and nothing on cooldown, nine dummies, no minions, its record saying so; and `scripts/e2e.sh
fx`, every ability of every champion cast there, drawn and heard, with a contact sheet a champion.
Measured: the golden hashes held (a checkpoint is a byte longer, `snapshot::VERSION` 2); in a
browser match 149 minions flashed and the walk was still exact, 204 frames over the suite's main
test against 208 before; in practice all eighty of the champions' abilities drawn and heard, at
most 10 sounds at once. A frame every two seconds in SwiftShader still stalls the page past the
server's 20 s of quiet at each switch of practice champion, and the page dials again.

Then the switch the fx suite now and then lost (`FX.md`, step 4): not a lost message but the last
match's snapshots, queued behind a slow frame and fed to the new match's client, which took its
clock (and at times its champion) from them and sent every command far into the server's future.
Each seating now has a stream of its own, named by the lobby in its `Match`, and the client takes
no other; a snapshot that doesn't decode moves nothing. An agent that stalls two seconds before
each switch (`el-bot/tests/online.rs`) dropped 60 of the last match's snapshots a switch and was in
the new match with the champion it asked for; without the fix the first switch went on as the old
champion, the server standing in for every command. The golden hashes don't move (nothing in the
sim changed); the wire has a field more in the `Match` message and nothing more in a snapshot,
and an older page or server simply takes any stream, as before.

Then the camera and the HUD, as MOBA players know them (`DESIGN.md`, "Controls" and "The HUD"): the
camera across the lane diagonally as ARAM's is, 56° down through a 40° lens, free to start and
locked with Y; the HUD in one panel at the bottom's middle, with abilities' painted icons and their
cooldowns swept clockwise, the champion's live portrait and stats, item icons, the allies' live
portraits down the left with their ultimates' orbs, a target frame, tooltips read from the sim's
tables, health bars ticked by the hundred, the shop in the middle with a Recommended row, the
death screen's grey and recap, and a square minimap turned as the camera turns.

Then the draw calls (`ART.md`, "What landed"; `scripts/e2e.sh draws` counts WebGL2's a frame, by
shader and mesh, which doesn't depend on the GPU): 189 to 217 a frame on the low tier and 289 to
316 on the high, to 92 to 108 and 146 to 159, about half. The bursts' pool drawn only while a burst
lasts, the plinths one mesh, health bars' backs opaque, and the HUD's text, slots and thin bars
drawn in fewer calls with the same look. What's left in the HUD is mostly its icons, portraits and
panels' gradients.

## 8. What the design said and the game didn't have, and what's left

First the rules `DESIGN.md` described that the sim didn't keep (`CONTENT_VERSION` 4,
`snapshot::VERSION` 3, protocol unchanged but for an order):
- **The trinket**: treats (Hearthbread), one to start and one more for each enemy turret the team
  destroys, six at most, eaten on 4: a little health and a moment's speed, 10 s apart.
- **Item actives**: four finished items with one (a shield, a burst of speed, a blast that slows, a
  heal), used on 1, 2, 3, 5, 6 and 7 as League's, their cooldowns their own. One order says both,
  `Order::Use { inv }` (the trinket is slot 6), predicted with the rest of the champion; what they
  do goes out as heals, shields and damage from `Source::Item` and `Source::Treat`, under the same
  per-team rules as every other source's. The HUD shows a slot's key and its seconds, and the
  treats beside the gold.
- **A fifth augment screen**: Encore (Gold) earns one, Prismatic, after the four.
- The server's bots eat treats when hurt and use the actives they buy.
- Rerolls banked across matches for signed-in wallets (two at most, one spent a reroll, one
  earned a match finished; a guest one a select), kept in the records directory.
- The decals ART.md left (cracks across the paving, snow drifted across the seams, in the
  ground's shader on the high tier) and the brush's sway.
Measured: with them alone the bots' matches ran longer and wider (12 seeds: a median of about 19
minutes, three past 28, and one still going at 40, everyone level 18 with six items and nothing to
spend on, the team ahead by 31 kills never ending it). The bots only ever pushed behind their
wave; now, two or more champions up (or the enemy's all down), they press on to the enemy's
foremost structure that can be hit, wave or not. Over 24 seeds every match ends, from 10:43 to
31:45, a median about 15 minutes; the golden bot match (seed 11) ends at 15:04. The golden hashes
hold native and wasm.

Then the screens around a match, which until now were a line of words in the middle: the page
connecting, in the lobby or the queue is a card (the time waited, who else is, the seconds before
the bots, a button in or out of the queue: `ToServer::Leave` had no caller), and a link gone for
good has a Reload; champion select is a screen of its own with the team as badges, the champion
held with its kit's icons and tooltips, the bench as tiles; a match over keeps its scoreboard up
under Victory or Defeat and the player's line, with Play again (the page used to stay on the
result until it was reloaded). On the way: the default font has no `·`, `×` or `–`, drawn as
boxes in the target frame's statuses and beside the treats; a fallen ally's portrait went blank
(its camera drew the body on the ground from chest height), and now keeps the last face, greyed;
the minimap no longer shows over the menus; the ping no longer names the seat.

Then the menu (Esc, or the button at the top left: `menu.rs`), in the game's own UI as Gates'
is (`AnthonE/Gates`, `render/pause.rs` and `settings.rs`), not the page's, so a desktop build has it
too: Controls (the layout, casting, the camera, and every key of the layout chosen), Graphics
(the tier, at the next load, and what's drawing now with its frame rate) and Sound (the page's
panel, `web/audio.js`, until now). Esc is the top thing first: a held cast, the shop, then the
menu. The keys are one table, as Before Colony's are (`el_client_core::controls`): the menu's
page, the HUD's key over each ability and a first match's strip of the essentials read it, and
the input code casts with its keys. Settings were URL parameters, remembered; they still are, and
the menu writes the same memory (`config::remember`: a desktop build keeps them in a file there).

Then the fx stage and the flipbooks (`FX.md`, step 7): one effect fired alone over a dark card and
a light card on a clock stepped 1/60 s a frame, shot into a measured strip by Gates' own shooter
(`scripts/fx.sh`, 296 effects by name, knobs to retune a recipe without a rebuild), and smoke, a
fireball and a hit's flash baked from a fluid simulation and lit six ways by the moon
(`art/tools/flipbooks.py`, one 1024² sheet pair, 460 KB). About fifty effects went through the
loop, one of each kind a family and the world's, and the missiles once the stage could fly one:
a hit's flash as wide as its star was and gone as fast, a buff shown in its first sixtieth, no
soot under a healer's ultimate, a fireball in a family's own colours, a shockwave that's a band
and not a cloud, a cast's flash that isn't pink smoke, dust and foam that don't outlast the hit
they came off, and a missile's head a hard point with a narrow streak behind it, where it was the
pale blob the suite had named. A strip of twelve exact frames takes about a minute in headless
Chromium.

Then the navigation mesh (`el-sim/src/nav.rs`), after a match played by hand. A probe of the grid's
A* found what it felt like: a click more than 770 units off the floor (the chasm, most of the
screen above and below the lane) did nothing; a walk that met a wall's stair-step corner stood there
until the next click, since a move never looked for a new way; and minions marching by the field's
gradient stuck on their own turrets' edges for minutes (59,264 of 385,710 minion ticks with nothing
to fight spent standing still, in an eight-minute bot match). Now the walkable cells are merged
into 382 rectangles joined by the edges they share; A* runs over those (each entered at the point
of its portal nearest where the last was) and the funnel pulls the corridor tight, turning a few
units off each wall's corner; a goal off the floor, however far, moves to the nearest place on it;
a move that stops short or is pushed off its way finds it again; and minions march by a flow laid
over the rectangles once a process, each step aimed at the first corner of the funnel through the
next six. The same probe: 400 move orders of 400 arrive (a quarter of them clicks off the floor),
90 marching minion ticks of 303,530 stand still, and deep overlaps between minions went from 124
to 3. `walk_clear` stopped walking on past a segment that ends on a grid corner. Paths still hold
sixteen corners; one that needs more stops at its sixteenth and the rest is found from there.

Then minions in a champion's way (`champ::round_minions`, `champ::detour`). A step that would take
a champion into a minion's body (either team's; a dash still goes through) turns along its edge at
full speed; a step that gains under half its length on the next corner, pressed against a clump it
can't slip through, puts two corners in front of it that go round the clump on the nearer side,
in the path it already has (nothing new on the wire or in a checkpoint). Sent onto a minion, it
stops against it. The prediction steps the same code against the minions of the last snapshot:
walking among a moving wave is corrected, now counted apart as bodies (p99 12 to 38 units, at most
87, over the netcode test's bad link), and walking anywhere else is as exact as before.

Then the frame, measured where it can be, after Riot's posts on League's frame rate: the
profiling series ("Random Acts of Optimization", 2015; "Profiling: Measurement and Analysis",
"Optimisation", "Real World Performance in League" and "The Case of the Missing Milliseconds",
2018), "Down the Rabbit Hole of Performance Monitoring" (2019) and "An Update on In-Game
Performance" (2018). What they say that this game didn't do: time the frame in milliseconds by
its parts, each with its own timer, and count its spikes, since an average hides them; hitches are
"more impactful than low average FPS", they land on ability casts, and the worst come from what
wasn't ready before the game began; and "without intervention, performance in an evolving
software product will inevitably degrade over time". The server needed none of it: VALORANT's
budget was 2.34 ms a frame for three games a core at 128 Hz, and a shard here runs 265 matches a
core at p99 at 30.
- **The frame's parts** (`el-client/src/frame.rs`): on wasm the main world's schedules and the
  render world's run on the page's one thread, so a mark at each boundary splits the frame's CPU
  time exactly: `pre`, `update` (the game), `post` (scenes, animation, transforms, the UI's
  layout), `last`, `extract`, `prepare`, `pipelines`, `draw` (the render graph encoded, submitted,
  presented) and `cleanup`; what's left of the interval is the page waiting on the display or the
  GPU. That's the wasm's own work, so headless Chromium measures it too, where only the
  rasterising is in software. In a match, spikes (over 16.7 ms) and hitches (over 50) are counted
  by the part that took most. `?bench=1`'s phases have their CPU's median, 99th percentile and
  parts beside their frame times.
- **What's built once a match is in view**: Bevy builds a render pipeline the first frame
  something visible needs it, and on wasm it builds it there and then (`create_pipeline_task`
  blocks). Counted and named with the match's frame (`pipelines_late`), with the textures and
  meshes added then.
- **The warm-up** (`el-client/src/warm.rs`): in the lobby, the queue and champion select, what a
  match will draw is drawn once, a speck in front of the camera: the bursts' two materials on a
  mesh with nothing in it, a live quad, each champion's and minion's model with the materials the
  match gives it (and a champion's again for the portrait's camera, under the map), and each
  thing not in view (`view.rs`'s hidden pools, the map's far places) with its own material on its
  mesh's layout, and a gizmo's line and circle (the move marker, the hover ring, an ability's
  indicator). The pieces go as the match comes into view; the other team's models, which come
  with the match, are warmed as they arrive. `?warm=0` leaves it all to the match.
- **`scripts/e2e.sh hitches`**: a match played through champion select, the match in view, the
  other team's models in, Q's indicator held, Q, W, E and Blink cast, down the lane to the first
  waves meeting, and `pipelines_late` held at 0. The match suite, which does more, logs its count:
  it named the gizmos' pipeline, built as it held Q's indicator, before they were warmed, and
  none after.

Measured (headless Chromium, the same match each time):
- Without the warm-up, on the low tier, 12 of the match's 24 pipelines were built once it was in
  view: the stone, the fogged ground and the champions' rim (twice: the main view and the
  portrait's multisampled one) in its first three frames, the bursts on the first cast (frame
  20), the live quads (28), the minions as the first wave came into sight (40), and a brazier's
  flame and a fogged mesh as the camera went down the lane (48, 49). The frames that built them
  took 22.7 s of CPU in SwiftShader, 13 hitches over 59 frames.
- With it: none of 27 on the low tier, the gizmos' two among them (3 hitches over 63 frames,
  SwiftShader's own drawing), and none of 27 in the match suite either; none of 35 on the high
  tier (shadows, HDR, multisampling), measured before the gizmos were warmed and the suite held an
  indicator. 56 pieces. Textures and meshes still arrive once the match is in view (15 and 11 by
  the first wave, 12 and 11 of them in its first frames), most with the other team's models:
  champion select shows a team only its own.
- The CPU's parts there are SwiftShader's and mean nothing for a real machine, beyond that they're
  counted; on one, `?bench=1` says them per phase.

Then the motion (`CHAMPIONS.md`, "The motion", "The second clips", "The stage"), the moba's feel,
which the first pass of the champions had left at "the right clip at the right moment". Client-side
only: nothing on the wire, in the record or in the sim. A strike's wind-up eased in, held on its
contact and followed through, still landing as the windup ends; two attacks a champion,
alternated; a stance each by what it holds; the legs running under a cast (each clip twice in a
model's graph, Bevy's masks); a flinch over the upper body when hit, a reel when the hit is heavy;
the figure turned in a few hundredths of a second instead of snapped at 30 Hz, leant into turns
and as it speeds up, pushed back from a hit and squashed as it lands; and from its sockets a
swing's arc, a casting hand's light, shots leaving the muzzle, a running foot's dust and the
player's own steps heard. The champions' own colours richer and warmly lit against the cold
stone, the team's rim softer, what they hold a quarter bigger, a blob of shadow on the low tier.
Eighteen clips came from Quaternius's CC0 Universal Animation Library, retargeted from its T-pose
onto each champion's A-pose (Meshy's credits were spent). And the anim stage, the fx stage's loop
for motion (`scripts/anim.sh`, 260 acts by name, knobs without a rebuild, a skill and a judge),
which found Meshy's slash striking a tenth of a second early and the rim drowning the textures.
Measured: the models 30 KiB bigger each (595 KiB over twenty); the golden hashes held.

Left, in no order:
- **A name**: a guest's is `?name=` or the server's; the page doesn't ask for one.
- **A real GPU.** Nobody has seen the game on one: the frame rate on either tier (the target is 60
  fps at 1080p on integrated graphics, and a ten-way fight at 60 on `high`), and the effects'
  share of the frame (`FX.md`, step 6). `?bench=1` (`el-client/src/bench.rs`) collects the
  numbers in one visit: eight phases of eight seconds over the map's places and a fight, each
  phase's frames a second and its median, 99th-percentile and longest frame, and its CPU's by
  part, as JSON (`window.__elBench`) to paste here.
- **The numbers from the field**, as Riot keeps them ("Down the Rabbit Hole of Performance
  Monitoring"): a small report a match from each page (`frame.rs`'s histogram of CPU work, its
  spikes by part, the tier, the API, the GPU's name, the canvas, the tick of the worst spike) to
  the server, kept beside the record. A slow moment reported is then replayed exactly at its tick
  (`?replay=`), which League's own replays can't do (its client isn't deterministic).
- **Animation for what's drawn**: a minion hidden in fog keeps its clips on its player, sampled
  every frame as far as Bevy's code reads (not measured); stopped while hidden, and the far ones
  at a lower rate (VALORANT animated every fourth frame on its servers, 75% less).
- **An effect's cost on the fx stage**: its vertices, draw calls and screen area times layers in
  `numbers.json` beside its look, with a budget (Riot's Rakan trail and Swain outline: "we should
  have known how expensive this effect was before we shipped it").
- **Gates on the numbers**: `match_tick`'s and the shard's instruction counts and the draws a
  frame against their last values in CI, as `pipelines_late` is (`hitches` runs with `EL_E2E=1`).
- **Listening.** The sounds were judged by their spectrograms and measures, not by ear.
- **Tuning by hand**: each ability's look (`FX.md`, step 5; the stage and its strips are the
  loop, `scripts/fx.sh`, and a dozen of the 296 have been through it), each champion's clip
  windows and its motion (`CHAMPIONS.md`; the anim stage is the loop, `scripts/anim.sh`, and a
  handful of its 260 acts have been through it).
- **Art**: an outline drawn as a line, where the rim stands in (`CHAMPIONS.md`); the HUD's last
  draw calls.
- **The announcer's and the music's files**: wired, optional, dropped in by name (`FX.md`).
- The agents' own team-view bots in the empty seats, where the server's bots sit now.
- **The operator's**: where the game server runs, the store's route to the page, and the
  listing. The kit is `ops/` now, the way oneshot is hosted (`ops/README.md`: a systemd unit, the
  certbot hook that copies a renewed chain and reloads the server with SIGHUP, the nginx block
  for the HTTP side behind the box's 443, `scripts/deploy-server.sh`), with one slot, since a
  restart takes the matches up again from their records. Not in their way any more: a server left
  running stopped taking new players once its self-signed certificate was a fortnight old
  (browsers refuse a pinned one past fourteen days), and a renewed Let's Encrypt file needed a
  restart; a running server remakes the one and reads the other again (`net::endpoint::rotate`,
  on SIGHUP and every hour, a test dialling with the new hash and the old). Still theirs: the
  port and the host in the unit and the nginx file are placeholders until the box says.

## 9. The desktop, the main menu, and Elo Pros

A desktop build (`eloram`, Linux and Windows) from the same crate as the browser's: the
browser-only halves (`platform/`, `transport/`, `net/`, `config/`, `audio/`) sit beside native
ones (wtransport over a tokio runtime, `settings.toml`, cpal with a no-alloc mixer in
`el_client_core::fx::out`, the Elo launcher through `crates/el-launcher`). The desktop client never
turns on glam's scalar maths (Bevy's glam won't build with it): its prediction is `glam::Vec2` only,
and the golden hashes hold with and without it, and on wasm. Run under Xvfb and lavapipe it plays
a match against a local server. Windows is cross-built (`x86_64-pc-windows-gnu`), not run here.

The main menu, after Gates' (`render/menu.rs`, `render/ui.rs`) in Eloram's colours, in the game's
own UI on both builds: PLAY (NORMAL, bots in the empty seats; RANKED, ten wallets rated on Elo
Pros), PRACTICE, WATCH (the server's records, live a minute behind), FRIENDS, NEWS, STORE,
PROFILE, OPTIONS (the Esc menu's pages) and, on the desktop, QUIT. A plain load opens it; a deep
link (`?queue=1`, `?practice=1`, `?watch=`) goes past it. LEAVE MATCH in the Esc menu lets the
seat go for good.

Protocol 7: `QueueRanked`; `About` after the Welcome (who the server knows the player as, and
whether it holds practice and ranked); `Ranked` (the store's queue's state) and `Refused`; a
seated `Leave` forgets the seat's token. `/online.json` says what each player is doing; a session
idle at the menu for 30 minutes is let go. The record's own protocol (`RECORD_PROTOCOL`) stays at 6,
so a deploy takes up live records and every past replay plays.

Elo Pros from the server (`el-server/src/elopros/`): a server key (`--keygen`, the SDK's signed
text, checked against the platform's vectors), each finished match's stats, unlocks and board
scores against `elo.json`'s definitions, a ranked match's result with its record's hash, both kept
in an outbox on disk until the store takes them, and the RANKED queue through the store's
matchmaker, seating its two sides here with no bots (`tests/elopros.rs` against a stand-in meter).
The store's side: the listing row (hidden until the page is published), the launcher manifest, the
hosted servers' row, the play block, and the per-title tables (scry-forge).

Then protocol 8 and the rest of the menu: parties (up to five on a server, the leader queues them
onto one side, NORMAL or RANKED); a ranked select someone leaves is called off and the others
queued again; FRIENDS and PROFILE read from Elo Pros (the friends texts and the platform's answers
checked against its own vectors, changes signed by the page's wallet or the launcher); REPORT A BUG
(F8) to the store's intake with a picture, and a desktop crash's note offered on the next start;
and the menu's backdrop, the Causeway shot from a match with the HUD off (`scripts/e2e.sh
backdrop`, `art/tools/menu_backdrop.py`).

## 10. The UI's look

The HUD and the menus had the right things in the right places and were made of flat rectangles
in a programmer's monospace. Now they have a material (`DESIGN.md`, "The look of the UI";
`el-client/src/skin.rs`): slate plates in rims of worked bronze with their free corners cut, ember
for what's ready, picked or to be pressed, Cinzel for what's carved and Roboto Condensed for what's
read at a glance.

- **Three UI shaders.** `plate.wgsl` draws a whole panel in one draw (the slab's gradient, grain
  and shade, the rim as a lit ridge, cut or rounded corners from a distance field, a glow that
  breathes, a sheen that crosses): the bottom panel, the score, the minimap's frame, the allies'
  rows, the tooltip, the shop, the scoreboard, the cards, the menus' panels, PLAY. `gauge.wgsl` is
  health and mana: gloss, ticks by the hundred, the chunk just lost held behind the fill, a shield,
  a low beat. `sparks.wgsl` is the braziers' sparks over the menu's backdrop. Normals are worked
  out in the shader, not from screen derivatives (they turn over between WebGL2 and WebGPU).
- **The screens**: the menu (the wordmark carved, an ember bar at the picked entry, the panels as
  one cut plate, PLAY lit with a sheen), champion select (carved names, bevelled badges, READY lit
  until it's said), the HUD (ability frames by state, icons set into them, the gauges, a score bar
  with each side's line), the augment cards (tall plates in their tier's colour: a band, a gem, the
  name carved), the shop, the scoreboard, the Esc menu, the death recap, the lobby's card and the
  banner. The screen's edge beats red under 30% health.
- **`scripts/e2e.sh ui`** shoots every screen at the design's 1600 by 900 (or `EL_UI_SIZE`), to look
  at before and after a change to the look.
- **What it costs.** Nothing is built once a match is in view (`hitches`: 0 pipelines late; a
  speck of each UI material is drawn from the first frame). A UI material is a draw of its own, so
  plates went only where they replace a panel's shadow, border and gradient or carry a state (the
  six ability frames); wells, slots and marks stayed plain nodes, which batch, and the icons' set-in
  is painted into their pictures. Fifteen plates a frame in a match. WebGL2's draws a frame
  (`scripts/e2e.sh draws`, the same three places, main and this measured on the same machine): 95
  to 156 on the low tier before and 104 to 142 after, 160 to 187 on the high before and 152 to 189
  after. The same, within what the scene itself moves between two matches. (The first cut had
  twenty-seven plates a frame and cost about twenty draws; the wells and the portraits' finishes
  went back to plain nodes.)

Not done: a real GPU's frame times (`?bench=1`) for the three shaders; the WebGPU module's pictures (it
lints and the shaders are the same WGSL, but only WebGL2's were shot).

## 11. Faces

A pass over every screen's picture (`scripts/e2e.sh ui`), worst first. What it found was the
portraits.

- **The live portrait was empty for some champions, and for any ally on the move.** Its camera
  framed a fixed height in front of the body, from the frame before's place. Kesh's stance
  crouches under that frame (a red square where its face should be, the whole match); a guard's
  stance turns the head away; at a low frame rate a running ally had left its own picture. The
  camera now reads this frame's transforms (after the propagation, before the frusta), frames the
  face over the neck's top by the head's own length, and stands square to the shoulders, eased.
  Only where bones are is read, never how they're turned: on these machine-made rigs a head's
  skin doesn't always follow its bone's turn (Brun's face, by its bone, was the back of his
  head). What a champion holds is left out of its portrait: a raised shield hid Liora and Pell.
- **A face a champion** (`faces.rs`, `web/assets/portraits/`, 221 kB for the twenty): where a
  champion was two letters on a coloured square (champion select's rows, card and bench, the
  scoreboard, the target frame) it's its face, taken from that same portrait in a sitting
  (`scripts/e2e.sh faces`). The initials stay underneath for a file that isn't in.
- The HUD's line is kills / deaths / assists (the champion's own assists were sent and not shown).

Seen and left: the scoreboard has no assists, minions or gold for the others (not on the wire: a
protocol change); a champion on the Causeway is small and dark against the paving at the default
height (a real GPU's picture should judge that, not SwiftShader's); Brun's and Brakka's faces are
a profile and a three-quarter (their stances: a sitting in a pose of its own would square them).

## 12. Two rules that weren't what they said

Found by three thousand bot matches (random champions, every seed its own headliner), and by the
first Gold screen of a match in the browser, which offered the three augments the numbers said it
would. `CONTENT_VERSION` 7; nothing on the wire or in a checkpoint's layout.

- **The augments offered were mostly the same few.** An offer was drawn as a place in the table of
  42, then the next augment of the screen's tier from there: the tiers lie in runs, so whatever
  came first after a run of the others took all of its draws. Keen Edge was on 81% of Silver
  screens, Earthshaker on 77% of Prismatic ones, Venom on 67% of Gold ones, and most of each tier
  on 7%. The draw is now among what fits, each as likely (three offers of fourteen: 21%), on a
  reroll too, from the seed's key or the server's secret (`rules.rs`,
  `a_tier_s_augments_are_offered_evenly`).
- **Short Rest matches didn't end.** Halved to the end, a death at level 18 is 20 s, and crossing the
  map takes about 30: the defenders were back before a won fight could take the base, and 33 of 51
  such matches were still going at 40 minutes (4 of the other headliners' 189). Timers are now
  halved until 12:00 and their own from there. A smaller cut kept to the end didn't do it (three
  quarters: 6 of 60 unfinished).

Measured after, on the same 240 seeds: 1 of Short Rest's 51 unfinished at 40 minutes, 3 of the
others' 189. The golden bot match (seed 11) ends at 16:57.

Seen and left: the few matches of any headliner still going at 40 minutes (about one in sixty); a
full build by about 10:30 with thousands of gold and nothing to spend it on; and, between bots, the
marksmen and enchanters far apart (Marret won 72%, Ulla 34%), some of it the bots', which never
cast a heal or a shield on an ally.

## 13. Passives

`DESIGN.md` gave every champion a passive and the sim had none: kits were four abilities out of the
same eight effects. Now each has one (`DESIGN.md`, "Champions"), as data like the abilities
(`content/passives.rs`), run by `passive.rs`: twelve kinds of trigger, most of them things the
game had no way to say before (standing still, walking, marks that burst, burns, stacks). `CONTENT_VERSION` 8, `snapshot::VERSION` 4, protocol 9 (the owner's state has nineteen fields
more; a passive's damage, heals and shields go as `Source::Passive`, in a code that was free).

- **Where it runs.** What comes of a champion's own walking, standing, casting and swinging is in its
  own tick, so the owner's prediction has it; what answers others (a guard, a toll, a burn's pulses)
  is the server's. A passive's own hits are never an ability's hit, an attack or a blow that counts,
  so nothing sets itself off. One place now does an ability's ops and then what answers its hit
  (`Match::ability_ops`), where five did.
- **Played** (`el-sim/tests/passives.rs`): a test a champion, of what sets its passive off and what
  doesn't.
- **The server's bots help their team.** They cast heals and shields on themselves only, so three
  enchanters' passives would never have fired in their hands; they now go to the most hurt ally in
  reach, and what helps the team around them is cast when one of it is hurt.
- **Tuned on what each does**, not on who wins (a passive isn't where a kit is put right): firings a
  minute and its share of what its champion deals, over bot matches. The first cut had three that
  hardly happened: Orrin's burst wanted three abilities on one champion in five seconds (one every
  two minutes; now two in eight), Liora's light came only from Bind (now from her attacks too), and
  Vire's stacks went out between hits.

Measured, 700 bot matches: a median of 16.8 minutes, 6 unfinished at 40. The winners between bots are
nearer each other but for the top three, whose kits were ahead before (the same bots without
passives: 36% to 69%; with: 40% to 65%, and Marret at 76%).

Seen and left: Marret, Vessa and Talmar want their base numbers looked at; the enemy isn't shown that
a passive is readied (Vessa's next shot looks like any other until it lands); the passives' hits wear
their family's impact, not one of their own, and aren't on the fx stage.

## 14. Marret, Vessa and Talmar

The three that won most between bots, brought back to the rest (`CONTENT_VERSION` 9). Each was found
out of line with its peers somewhere in particular, by what it dealt a minute and to what:

- **Marret**: Salvo fell nine times at a fifth of her attack damage each: 180% over an area, from
  1,400 away (only Sefa's Tempest, around herself, adds up to as much): 90% now, and less a fall.
  Range 575 to 525, a little off her attacks, Ricochet 110% to 85%.
- **Vessa**: 640 health and 100 a level at a mage's range, more than any other champion there: 590
  and 90. Range 550 to 525. Piercing Bolt, through everyone every five seconds, 100% to 85%.
- **Talmar**: every ability hits all in its way, the most wave cleared of anyone: Backwash, Riptide and
  Breaker each a little less. His attacks, the most of what he deals, 64 and 3.5 a level to 61 and
  3.1; 30 health and 6 a level off.

Bot matches, dealt as a match deals, each champion's strength fitted from who was on both sides
(about 1,050 before and 1,390 after, give or take 4 points): Marret 68% to 59%, Vessa 67% to 61%,
Talmar 59% to 58%, a median of 17 minutes to 18.

What moved them wasn't what was expected, and is worth knowing for the next: between bots a
marksman's wins follow their **range** (75 units is about ten points) and hardly its damage, since a bot
walks to its range and stands there; Talmar's followed his attacks, not his abilities or his health.
300 matches can't tell 56% from 65%, and dealing the three into every match hid what one marksman is
worth when the other side has none: over a thousand, dealt as they are.

Then **Torek**, level with the highest once those three came down (`CONTENT_VERSION` 10). Shell was
the most any ability but an ultimate dealt to champions a minute, and what he won with: his range
(600 to 525) and Bombardment, cut to try them, moved nothing. 70 and 40 a rank to 60 and 30, 60% of
ability power to 50%, 7 to 5 s to 8 to 6, thrown 1,100 to 1,000. 61% to 58% (1,390 matches each,
give or take 3).

Then **the five lowest** (`CONTENT_VERSION` 11), each given more of what its kit is for, and of what
moved it when tried: damage, a body, attacks and help, one at a time.

- **Ulla**: Bloom 70 and 30 a rank to 90 and 40, 40% to 50% of ability power; Thorns 30 to 40 of each.
  41% to 45%.
- **Vire**: Sweep a little harder, 20 health and 5 a level. Close In more often made it worse: it
  only dives the sooner. 42% to 46%.
- **Oda**: Road Stone and Hearth more, Long Road's shield 100/160/220 to 130/200/270, attacks 56 to 60
  and a little faster, 15 health. 42% to 44%.
- **Mira**: Glow's gift to the team, 30 ability power and 15 attack damage to 45 and 22. 43% to 45%.
- **Nimra**: Whiteout reached 450 round a mage who fights at 525 with no dash: 550 now. Rime 10 and 6
  a pulse to 16 and 8; Shard, Cold Snap's root and her health a little up. 42% to 48%.

(About 4,000 matches before and 5,000 after, give or take 2 points; Nimra's after from 1,388, give or
take 3.) The spread of all twenty, as one standard deviation, is 8.1 points with the passives' first
numbers, 6.5 with the top four brought down, 5.7 now.

On the way, a fault in the server's bots: they cast whatever goes off around them only with an enemy
within 300, whatever it reached, so Whiteout, Hold the Bell and Tempest were kept for a brawl. They
now cast at what it reaches. Holding a finisher (Execution, Verdict) for a wounded enemy was tried
too, didn't show it helped, and went.

Seen and left: the four enchanters were all still in the lower half (43% to 45%), and it was the bots
that played them (section 15). Marret, Vessa, Talmar and Seren were at the top (58% to 59%). Bots
don't dodge, which flatters whoever stands far off, so none of these is worth taking to the middle
before people have played them.

## 15. Bots that play for their team

The server's bots knew of no one but the nearest enemy. An enchanter walked at it like a fighter,
and Liora's Sanctuary, a field that heals her allies, was laid under the enemy. What they do now is in `DESIGN.md` ("A match"); `el-sim/tests/bot.rs` holds each of it.

Judged by playing them: the new bots one side, the old the other, sides changed about, on matches not
used to tune them. **71% of 896** (give or take 3); an enchanter dies 5.0 times a match for 7.7, a
marksman or mage 7.4 for 8.4, and a quarter more is healed and shielded.

- **Guarding alone won nothing.** The first cut stood an enchanter behind its carry at all times: more
  kills, fewer deaths, and 48% of matches, since one that only guards never pushes. A run of 300 had
  said 55%; 600 more said not. It guards in a fight and pushes out of one.
- **Two sides that heal don't finish.** 3% of matches went past 40 minutes (0.7% before), the
  likelier the more enchanters were dealt: a side two champions up would leave a base turret for the first
  defender back. Finishing the structure in front of them brought it back to 1%, a median of 17
  minutes, and most of the 71%.
- **The enchanters weren't weak.** With nothing changed in their numbers Ulla went from 43% to 52% and
  Liora from 44% to 51%. The spread of all twenty is 5.0 points (5.7).

Bots' orders are in the record like anyone's, so no `CONTENT_VERSION`; the golden hashes moved, since
bots play those matches.

Seen and left: Vessa is highest (60%), Kesh lowest (41%): a bot dives and doesn't wait for its moment.
They don't dodge a skillshot, and have the one difficulty, harder now.
