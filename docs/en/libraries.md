# Libraries

[Español](../es/bibliotecas.md) · [Back to the start](../../README.md)

Vampire comes with **203 libraries**. There is nothing to install: write `import` with the name in the header, and only the functions you use end up in your program.

To see everything a library has:

```bash
vampire map physics2d
```

Each name links to its code, with comments on how to use it. Those comments are in Spanish.

[Window and drawing](#window-and-drawing) · [3D](#3d) · [Sound](#sound) · [World and movement](#world-and-movement) · [Game basics](#game-basics) · [Characters](#characters) · [Data](#data) · [Text and numbers](#text-and-numbers) · [System](#system) · [Menus and controls](#menus-and-controls) · [Physics](#physics) · [Scenes and objects](#scenes-and-objects) · [Game pieces](#game-pieces) · [Worlds](#worlds) · [Numbers](#numbers) · [Animation](#animation) · [Online](#online) · [Selling](#selling) · [Debugging](#debugging) · [Media](#media)

## Window and drawing

| | |
|---|---|
| [`window`](../../lib/window.vamp) | Window, drawing, keyboard, mouse, touch and canvases |
| [`image`](../../lib/image.vamp) | Images: load, edit pixel by pixel and save |
| [`sprite`](../../lib/sprite.vamp) | Sheets and frame animations |
| [`font`](../../lib/font.vamp) | Letters from any TTF or OTF typeface |
| [`camera`](../../lib/camera.vamp) | The camera that follows the character, and who films it |
| [`cloth2d`](../../lib/cloth2d.vamp) | Capes, hair and flags that wave, in 2D |
| [`lighting2d`](../../lib/lighting2d.vamp) | Lights and shadows in 2D |
| [`particles`](../../lib/particles.vamp) | Particles: fire, smoke and sparks |
| [`color`](../../lib/color.vamp) | Color mixes and gradients |
| [`ui`](../../lib/ui.vamp) | Menus, tables, trees, dialogs and bars |
| [`richtext`](../../lib/richtext.vamp) | Text with colors, pictures and moving letters |
| [`text_editor`](../../lib/text_editor.vamp) | A large text field, with selection and colors |
| [`video`](../../lib/video.vamp) | Movies and webcam |
| [`drawing`](../../lib/drawing.vamp) | Smooth shapes, shadows, gradients, trails and masks |
| [`svg`](../../lib/svg.vamp) | SVG drawings at any size |
| [`atlas`](../../lib/atlas.vamp) | Join drawings into one sheet, and read Aseprite files |
| [`desktop`](../../lib/desktop.vamp) | Icons, notifications, screens and other things of the system |
| [`shaping`](../../lib/shaping.vamp) | Arabic, Hebrew, and where to break a line in each language |
| [`effects2d`](../../lib/effects2d.vamp) | Lightning, lasers, waves, flashes and scene transitions |
| [`normal_lighting2d`](../../lib/normal_lighting2d.vamp) | Light with relief on 2D drawings |

## 3D

| | |
|---|---|
| [`render3d`](../../lib/render3d.vamp) | Draw in 3D: lights, shadows, materials and fog |
| [`mesh`](../../lib/mesh.vamp) | Shapes and terrain in 3D |
| [`model3d`](../../lib/model3d.vamp) | Characters and objects from Blender, with animations |
| [`physics3d`](../../lib/physics3d.vamp) | 3D physics: collisions, joints, characters and cars |
| [`particles3d`](../../lib/particles3d.vamp) | Particles in 3D: fire, smoke, sparks, rain |
| [`terrain`](../../lib/terrain.vamp) | Terrain you can sculpt, paint and fill |
| [`softbody`](../../lib/softbody.vamp) | Cloth, ropes and soft bodies |
| [`csg`](../../lib/csg.vamp) | Subtract, join and split solids |
| [`light_baker`](../../lib/light_baker.vamp) | Light calculated in advance |
| [`shader`](../../lib/shader.vamp) | Effects: glow, blur, old screen, or your own |
| [`post`](../../lib/post.vamp) | Cinema effects: glow, focus, reflections and color |
| [`sky`](../../lib/sky.vamp) | Day and night, clouds, stars and weather |
| [`mesh_tools`](../../lib/mesh_tools.vamp) | Reduce, bevel, smooth and unwrap meshes |
| [`voxel`](../../lib/voxel.vamp) | Worlds of cubes and smooth surfaces |
| [`lines3d`](../../lib/lines3d.vamp) | Lines and trails in 3D |
| [`scene3d`](../../lib/scene3d.vamp) | 3D objects inside one another |
| [`camera3d`](../../lib/camera3d.vamp) | Cameras that follow, orbit and film |
| [`curves`](../../lib/curves.vamp) | Curves and paths in 3D |
| [`water`](../../lib/water.vamp) | Seas with waves, lakes and rivers |
| [`foliage`](../../lib/foliage.vamp) | Trees made by code, and grass that bends when stepped on |
| [`text3d`](../../lib/text3d.vamp) | Letters with thickness |
| [`panel3d`](../../lib/panel3d.vamp) | Menus and screens inside the world |
| [`portal`](../../lib/portal.vamp) | Doors that show another place |
| [`gpu_particles`](../../lib/gpu_particles.vamp) | Hundreds of thousands of particles on the graphics card |
| [`shader_graph`](../../lib/shader_graph.vamp) | Effects built from pieces, without writing shader code |
| [`compute`](../../lib/compute.vamp) | Huge calculations on the graphics card |
| [`lightmap`](../../lib/lightmap.vamp) | Light calculated in advance, stored in an image |
| [`raytracer`](../../lib/raytracer.vamp) | Light ray by ray, for cover images |
| [`gltf_export`](../../lib/gltf_export.vamp) | Save models as glTF |
| [`fbx`](../../lib/fbx.vamp) | Open FBX models |
| [`vr`](../../lib/vr.vamp) | Virtual reality headsets |
| [`augmented`](../../lib/augmented.vamp) | 3D things on top of a printed sheet |

## Sound

| | |
|---|---|
| [`audio`](../../lib/audio.vamp) | Effects and music in WAV, OGG and MP3, channels and microphone |
| [`music`](../../lib/music.vamp) | Layered music, playlists and beat |
| [`subtitles`](../../lib/subtitles.vamp) | Subtitles that follow the voice |
| [`sequencer`](../../lib/sequencer.vamp) | Music from notes, patterns and MIDI files |
| [`speech`](../../lib/speech.vamp) | Read text aloud, and invented voices |
| [`voice_commands`](../../lib/voice_commands.vamp) | Understand words you taught it |
| [`voice_chat`](../../lib/voice_chat.vamp) | Players talking to each other |
| [`fourier`](../../lib/fourier.vamp) | Which frequencies a sound is made of |

## World and movement

| | |
|---|---|
| [`scene`](../../lib/scene.vamp) | A tree of objects: parents, children and groups |
| [`physics2d`](../../lib/physics2d.vamp) | 2D physics: collisions, joints and rays |
| [`navigation`](../../lib/navigation.vamp) | Paths through areas, and flow fields |
| [`animation`](../../lib/animation.vamp) | Keyframes, blending and skeletons |
| [`tween`](../../lib/tween.vamp) | Smooth transitions |
| [`geometry`](../../lib/geometry.vamp) | Positions, shapes, rotations and matrices in 2D and 3D |
| [`grid`](../../lib/grid.vamp) | Maps of cells, and paths through them |
| [`tilemap`](../../lib/tilemap.vamp) | Tile maps made with Tiled or LDtk |
| [`noise`](../../lib/noise.vamp) | Noise to create worlds |

## Game basics

| | |
|---|---|
| [`input`](../../lib/input.vamp) | Actions with keyboard, mouse and gamepads |
| [`timer`](../../lib/timer.vamp) | Alerts after a while |
| [`state_machine`](../../lib/state_machine.vamp) | The states of a character |
| [`random`](../../lib/random.vamp) | Random numbers |
| [`savegame`](../../lib/savegame.vamp) | Save and load games |
| [`localization`](../../lib/localization.vamp) | The game in several languages |
| [`network`](../../lib/network.vamp) | Online games, TCP and UDP, also encrypted |
| [`replication`](../../lib/replication.vamp) | Other players moving smoothly |
| [`websocket`](../../lib/websocket.vamp) | Talk to browsers and web servers |
| [`port_mapping`](../../lib/port_mapping.vamp) | Ask the router to open a port |

## Characters

| | |
|---|---|
| [`npc`](../../lib/npc.vamp) | Personality, emotions, memories and dialogue |
| [`behavior`](../../lib/behavior.vamp) | Move, sense and decide |
| [`behavior_tree`](../../lib/behavior_tree.vamp) | Decision trees |
| [`behavior3d`](../../lib/behavior3d.vamp) | Chase, flee and surround in 3D |
| [`crowd`](../../lib/crowd.vamp) | Crowds that do not bump into each other |
| [`tactics`](../../lib/tactics.vamp) | Cover and danger maps |
| [`schedule`](../../lib/schedule.vamp) | Daily routines |
| [`navigation3d`](../../lib/navigation3d.vamp) | Paths in 3D |
| [`neural`](../../lib/neural.vamp) | Networks that learn |

## Data

| | |
|---|---|
| [`json`](../../lib/json.vamp) | Read and write JSON |
| [`csv`](../../lib/csv.vamp) | CSV tables |
| [`xml`](../../lib/xml.vamp) | Read and write XML |
| [`config`](../../lib/config.vamp) | Configuration files |
| [`compression`](../../lib/compression.vamp) | Compress, and ZIP files |
| [`encoding`](../../lib/encoding.vamp) | Base64, hexadecimal, web addresses and HTML |
| [`set`](../../lib/set.vamp) | Sets, without repeated values |
| [`deque`](../../lib/deque.vamp) | Queues open at both ends |
| [`priority_queue`](../../lib/priority_queue.vamp) | Queues with priority |
| [`cache`](../../lib/cache.vamp) | Remember what is costly to calculate |
| [`binary`](../../lib/binary.vamp) | Data in few bytes |
| [`serialize`](../../lib/serialize.vamp) | Save and read any value automatically |
| [`settings`](../../lib/settings.vamp) | The player's settings, saved automatically |
| [`assets`](../../lib/assets.vamp) | Load each file once, little by little, and notice changes |
| [`yaml`](../../lib/yaml.vamp) | Read and write YAML and TOML |
| [`database`](../../lib/database.vamp) | SQLite databases |
| [`mods`](../../lib/mods.vamp) | Let others add things to the game |

## Text and numbers

| | |
|---|---|
| [`regex`](../../lib/regex.vamp) | Search with patterns |
| [`format`](../../lib/format.vamp) | Numbers ready to show |
| [`math`](../../lib/math.vamp) | Roots, angles and rounding |
| [`decimal`](../../lib/decimal.vamp) | Exact decimals, for money |
| [`bigint`](../../lib/bigint.vamp) | Enormous integers |
| [`complex`](../../lib/complex.vamp) | Complex numbers |

## System

| | |
|---|---|
| [`datetime`](../../lib/datetime.vamp) | Dates, times and stopwatches |
| [`path`](../../lib/path.vamp) | File paths |
| [`filesystem`](../../lib/filesystem.vamp) | Whole folders |
| [`arguments`](../../lib/arguments.vamp) | Options the program is opened with |
| [`logging`](../../lib/logging.vamp) | A record of what happens |
| [`parallel`](../../lib/parallel.vamp) | Do several things at once |
| [`process`](../../lib/process.vamp) | Open other programs |
| [`http`](../../lib/http.vamp) | Ask and send over the internet |
| [`hashing`](../../lib/hashing.vamp) | Data fingerprints |
| [`encryption`](../../lib/encryption.vamp) | Encrypt, sign and agree on keys |
| [`secrets`](../../lib/secrets.vamp) | Passwords and secret codes |

## Menus and controls

| | |
|---|---|
| [`layout`](../../lib/layout.vamp) | Rows, columns and things stuck to a corner |
| [`hud`](../../lib/hud.vamp) | Health bars, minimap, markers, damage numbers and notices |
| [`charts`](../../lib/charts.vamp) | Line, bar, pie and radar charts |
| [`accessibility`](../../lib/accessibility.vamp) | Colors for color blindness, large letters and less motion |
| [`input_actions`](../../lib/input_actions.vamp) | Combos, buffered buttons, hold and double tap |
| [`input_recording`](../../lib/input_recording.vamp) | Record what is pressed and repeat it exactly |
| [`touch_controls`](../../lib/touch_controls.vamp) | On-screen sticks and buttons, and gestures |
| [`gyro`](../../lib/gyro.vamp) | Aim by moving the gamepad |
| [`local_players`](../../lib/local_players.vamp) | Several players on one screen |
| [`midi_input`](../../lib/midi_input.vamp) | MIDI keyboards and knobs |

## Physics

| | |
|---|---|
| [`physics2d_kit`](../../lib/physics2d_kit.vamp) | Ropes, jelly, ragdolls, cars and water in 2D |
| [`physics3d_kit`](../../lib/physics3d_kit.vamp) | Ragdolls with strength, things that break, and several cores |
| [`vehicles`](../../lib/vehicles.vamp) | Cars with gears, motorbikes, boats, planes and helicopters |
| [`fluid`](../../lib/fluid.vamp) | Liquids made of drops |

## Scenes and objects

| | |
|---|---|
| [`entities`](../../lib/entities.vamp) | Thousands of objects made of data |
| [`blueprint`](../../lib/blueprint.vamp) | Templates to create copies of objects |
| [`scene_file`](../../lib/scene_file.vamp) | Scenes stored in files |
| [`scene_manager`](../../lib/scene_manager.vamp) | Switch between scenes |
| [`signals`](../../lib/signals.vamp) | Messages between parts of the game |
| [`object_pool`](../../lib/object_pool.vamp) | Reuse objects instead of creating them |
| [`spawner`](../../lib/spawner.vamp) | Waves, and objects that appear |
| [`streaming`](../../lib/streaming.vamp) | Load the world in pieces |
| [`spatial`](../../lib/spatial.vamp) | Quickly find what is nearby |
| [`game_loop`](../../lib/game_loop.vamp) | Fixed steps, pause and slow motion |
| [`coroutine`](../../lib/coroutine.vamp) | Actions that last several frames |
| [`undo`](../../lib/undo.vamp) | Undo and redo |

## Game pieces

| | |
|---|---|
| [`health`](../../lib/health.vamp) | Health, shields and damage by type |
| [`combat`](../../lib/combat.vamp) | Hits, defenses and knockback |
| [`stats`](../../lib/stats.vamp) | Strength, speed, and effects that change them |
| [`ability`](../../lib/ability.vamp) | Powers with cost and cooldown |
| [`inventory`](../../lib/inventory.vamp) | Backpack, equipment, loot and recipes |
| [`quest`](../../lib/quest.vamp) | Quests and goals |
| [`dialogue`](../../lib/dialogue.vamp) | Conversations with options |
| [`turns`](../../lib/turns.vamp) | Turn-based games |
| [`cards`](../../lib/cards.vamp) | Decks and cards |
| [`board`](../../lib/board.vamp) | Boards |
| [`rhythm`](../../lib/rhythm.vamp) | Rhythm games |
| [`building`](../../lib/building.vamp) | Build on a grid |
| [`racing`](../../lib/racing.vamp) | Races, laps and positions |
| [`platformer`](../../lib/platformer.vamp) | A platform game character |
| [`topdown`](../../lib/topdown.vamp) | A character seen from above |
| [`first_person`](../../lib/first_person.vamp) | First and third person characters |

## Worlds

| | |
|---|---|
| [`worldgen`](../../lib/worldgen.vamp) | Islands, dungeons and cities made by code |
| [`hexgrid`](../../lib/hexgrid.vamp) | Hexagon boards |
| [`autotile`](../../lib/autotile.vamp) | Tiles that join by themselves |
| [`regions`](../../lib/regions.vamp) | Areas, and what touches what |
| [`polygon`](../../lib/polygon.vamp) | Join, cut and widen shapes |
| [`lsystem`](../../lib/lsystem.vamp) | Plants and texts that grow by rules |

## Numbers

| | |
|---|---|
| [`statistics`](../../lib/statistics.vamp) | Averages, curves and tests |
| [`simd`](../../lib/simd.vamp) | Many calculations at once |

## Animation

| | |
|---|---|
| [`animator`](../../lib/animator.vamp) | Animation states, blends and layers |
| [`timeline`](../../lib/timeline.vamp) | Scenes on a timeline |
| [`skeleton2d`](../../lib/skeleton2d.vamp) | 2D characters with bones and skin |
| [`spine`](../../lib/spine.vamp) | Read Spine and DragonBones characters |
| [`rigging3d`](../../lib/rigging3d.vamp) | Feet on the ground, hair, and animations from another character |
| [`procedural_walk`](../../lib/procedural_walk.vamp) | Legs that walk by themselves |
| [`lip_sync`](../../lib/lip_sync.vamp) | Mouths that follow the voice |

## Online

| | |
|---|---|
| [`reliable`](../../lib/reliable.vamp) | Fast messages that still arrive, and testing with a bad network |
| [`remote_calls`](../../lib/remote_calls.vamp) | Call functions on another computer |
| [`state_sync`](../../lib/state_sync.vamp) | The state of the match copies itself |
| [`rollback`](../../lib/rollback.vamp) | Go back and repeat, for fighting games |
| [`lag_compensation`](../../lib/lag_compensation.vamp) | Count the shot the player saw |
| [`lobby`](../../lib/lobby.vamp) | Rooms, fair matches and games on the same network |
| [`relay`](../../lib/relay.vamp) | Connect players behind their routers |
| [`online`](../../lib/online.vamp) | Your own server: accounts, records, cloud and chat |

## Selling

| | |
|---|---|
| [`steam`](../../lib/steam.vamp) | Steam achievements, cloud and expansions |
| [`purchases`](../../lib/purchases.vamp) | What the player bought, and signed codes |
| [`ads`](../../lib/ads.vamp) | Your own ads, and rewards for watching them |
| [`analytics`](../../lib/analytics.vamp) | How people play, with permission and without names |
| [`reminders`](../../lib/reminders.vamp) | Reminders on the desktop |
| [`splash`](../../lib/splash.vamp) | The logos at the beginning |
| [`crash_report`](../../lib/crash_report.vamp) | What happened when the game closed by itself |

## Debugging

| | |
|---|---|
| [`debug_draw`](../../lib/debug_draw.vamp) | Drawings to see what happens inside |
| [`console`](../../lib/console.vamp) | A command console inside the game |
| [`profiler`](../../lib/profiler.vamp) | Where the time of each frame goes |
| [`inspector`](../../lib/inspector.vamp) | See and change values while playing |
| [`image_compare`](../../lib/image_compare.vamp) | Check that the screen looks the same |
| [`playtest`](../../lib/playtest.vamp) | Play by itself thousands of times |
| [`job_graph`](../../lib/job_graph.vamp) | Tasks on several cores that wait for each other |

## Media

| | |
|---|---|
| [`recorder`](../../lib/recorder.vamp) | Record the game as a video or GIF |
| [`video_convert`](../../lib/video_convert.vamp) | Use videos in any format |
