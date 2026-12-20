# Open band

Open band is an experimental Rust rhythm game built with Bevy. The goal is Rocksmith-style gameplay for real guitar and bass, with MIDI drums and microphone vocals.

The current project is an input and gameplay prototype. It proves the real-time instrument pipeline before adding songs, charts, richer scoring rules, and polished presentation.

## Current Features

- Bevy `0.20.0-rc.1` application and state management.
- Dedicated instrument worker thread separate from the Bevy gameplay thread.
- CPAL audio input for any number of configured `Strings`/`Voice` instrument slots:
  - Electric guitar or bass through a 1/4-inch-to-USB audio interface.
  - Vocal microphones.
- Any number of `Strings` slots, each with a configured tuning (loaded from the
  `tunings/` library) and a detector profile
  (polyphonic for chords, per-string for bass-style physical strings).
- MIDI input for electronic drums, with any number of `Percussion` slots.
- Audio onset detection with normalized YIN-style pitch estimation.
- Polyphonic FFT pitch tracking, with up to six simultaneous notes.
- Monophonic YIN-style tracking retained for vocals, with note start, sustain, and release events.
- Note-duration events report elapsed playing time in seconds for tracked notes.
- Adaptive low-level onset gating for quieter plucks.
- Confidence-gated pitch estimation: low-confidence YIN reads are rejected without starting the onset debounce interval. Per-string mono tracking confirms an initial pitch across two analysis windows, adding one hop of delay to reduce transient false starts.
- A dedicated per-string energy tracker supplements the general YIN detector for open-string navigation, so a fresh pluck can register while another string is still ringing. It shares the normalized event stream, but suppresses open-string guesses on the lane already tracked by YIN (including held fretted notes). Fallback candidates require some fundamental-frequency energy to reduce false starts from higher harmonics; very weak fundamentals may be missed. When mono tracking takes over a short, closely matching fallback note, the detector continues its existing note lifecycle instead of emitting a second start. Other fallback notes send matching release events when the winning string changes or the signal falls silent.
- Pitch-to-lane mapping for strings and vocals.
- MIDI drum note mapping to gameplay lanes.
- Calibration tuners with open-string feedback for strings and nearest-note/cents feedback for voice.
- Voice tuning rejects low-level input and clears the detected note when a confident pitch or sufficient level is no longer present.
- Live audio inputs are monitored through the default output while the application is running. Use headphones or mute nearby speakers to prevent microphone feedback.
- Timing calibration screen with a moving beat target before chart gameplay.
- Home screen with direct access to the live session and setup tools.
- Persistent setup settings stored in `open-band-settings/settings.json`.
- Toggleable live-session input debug window with pitch, string, note, lane, and signal data.
- Waterfall diagnostic history keeps each row's original noise-floor color scale as it scrolls downward.
  Each row's displayed range is capped at 60 dB below its strongest bin, so a loud note
  over a near-silent noise floor shows graded leakage instead of a solid white row.
  Its **Noise floor** button controls the detectors as well as the display: when OFF, the
  input worker's detectors hold their adaptive noise floor at zero so only the fixed
  minimum thresholds gate note detection, and the history repaints with a fixed
  -60 to 0 dB magnitude scale. The choice is shared with the worker and persists while
  the app runs, including when leaving and re-entering Waterfall; it is not saved to
  the settings file. The view still uses a windowed FFT and log-pitch bins, not raw
  waveform samples.
- Basic falling-note highway and keyboard fallback controls.

## Running

Install the system audio and MIDI development libraries required by CPAL and `midir` for your Linux distribution. On Debian or Ubuntu, this commonly includes ALSA development packages:

```bash
sudo apt install libasound2-dev libudev-dev
```

Then run:


To feed a WAV recording through the detector instead of a hardware input, set
slot, or a 4-string default if none is configured):

The application opens on Home. Choose `Live Session` to start playing immediately with saved settings, or choose `Set Up` to configure devices and calibration. Input Setup can still be revisited at any time.

## Controls

Menus with a `>` selection marker also respond to the mouse: hovering an option moves
the selection to it, and left-clicking an option activates it (like pressing `Enter`).
This covers the Home and Set Up menus, the Songs list, Input Setup slot focus, the
Recorder rows, the editor chart picker, and the editor's note-field and bulk-edit menus.

### Device Selection
are supported (e.g. two `Strings` slots for guitar and bass).

| Key | Action |
| --- | --- |
| `Up` / `Down` | Move focus between slots |
| `Left` / `Right` | Cycle the focused slot's device (audio devices for `Strings`/`Voice`, MIDI ports for `Percussion`) |
| `N` | Add a new slot (defaults to `Strings`) |
| `X` | Remove the focused slot |
| `K` | Cycle the focused slot's kind (`Strings` -> `Percussion` -> `Voice`) |
| `[` or `]` | Cycle to the previous or next tuning for the focused `Strings` slot (from `tunings/`) or kit for a `Percussion` slot (from `kits/`) |
| `P` | Toggle the focused `Strings` slot's detector profile (polyphonic vs. per-string) |
| `Enter` | Continue to calibration |

For a synthetic string input, choose **Debug Keyboard (E1 A1 D2 G2)** as the
device for a Strings slot. Its tuning is fixed to standard four-string bass.
Keyboard input is active in the tuner, Waterfall, Live Session, and chart play,
but not in menus or the editor. Each row runs from the open string on the
left to higher frets on the right; if multiple keys on a row are held, the
highest fret sounds.

| String | Keys, from open upward |
| --- | --- |
| E1 | `z x c v b n m , . /` |
| A1 | `a s d f g h j k l ; '` |
| D2 | `q w e r t y u i o p [ ] \` |
| G2 | `1 2 3 4 5 6 7 8 9 0 - =` |

The worker synthesizes audio for the selected detector; it is not a MIDI
device or an audio-monitor output. While selected, number-key tuner shortcuts
and Live Session's `A S D F G` hit keys are disabled to avoid conflicts.

### Calibration

Calibration lists the currently configured slots; press the number key matching a slot
(`1`-`9`, in configured order) to select it for calibration.
For audio slots, the meter shows raw microphone RMS separately from pitch detection, so
an active input stream is visible even when the tuner cannot identify a note. The
bottom of the calibration screen shows the current estimated pitch and nearest note,
pitch confidence, adaptive noise floor, live signal level, and peak for diagnosing inconsistent voice detection.
Tuner readings remain fixed-height and use `--` placeholders until a pitch is detected.
| Key | Action |
| --- | --- |
| `1`-`9` | Select a configured instrument slot |
| `Enter` | Accept calibration and return to Set Up |

### Bass Latency Calibration

| Key | Action |
| --- | --- |
| `Space` | Tap with the moving beat line to measure timing offset |
| `Enter` | Accept the latency result and return to Set Up |

### Home and Setup Navigation

The Home screen has four options: `Live Session`, `Songs`, `Editor`, and `Set Up`. Choose with `Up` / `Down` or `1`-`4`, then press `Enter`.

Songs opens the chart browser. Select a chart with `Up` / `Down` and press `Enter`.
The prototype supports up to three string instruments, one MIDI drum kit, and two
microphone vocalists. Configure their devices in Input Setup first.

Press `R` on the Songs screen to opt in to recording the bound audio inputs for the
next song. Recording starts during the count-in and stops when gameplay ends or is
exited; the choice resets for each song. Detection remains active while recording.
The review and Songs screens show the take location or a recording error.

Each take in `recordings/takes/` contains a separate mono 32-bit float WAV at each
bound audio input's original sample rate, plus `take.json` with the chart snapshot,
bindings, input configuration, callback timing, and capture status. The debug
keyboard source is identified as synthetic. Open an individual WAV in the developer
annotation tool below. MIDI inputs are not recorded yet; a take with bound MIDI is
marked incomplete. Dropped callback blocks, device errors, missing audio, and missing
stop boundaries also mark a take incomplete, with details in `take.json`.

Gameplay audio is forwarded through a separate bounded recording queue and writer,
so detector queue backlogs do not remove samples from the take. If the recording
queue itself overflows, the take is marked incomplete; live detection can still lag
or drop frames independently.

The saved timing is based on callback arrival and an estimated song clock anchor,
not hardware capture timestamps. It does not account for device latency, scheduling,
or game-clock changes, and cannot yet guarantee alignment between inputs and the
chart. Loss counting begins when the worker accepts the request. Recording is not
available in WAV replay mode (`BAND_HERO_RECORDING`).

Multi-part songs open the Players screen for explicit
assignments: `Up` / `Down` selects a part, `Left` / `Right` cycles its input, and
`Enter` confirms. Leave unwanted parts set to `Not playing`; only selected parts
need compatible inputs. At least one part must be selected, and an input cannot be
shared by two active parts. Inactive tracks do not create highways or vocal strips,
enter tuning checks, or contribute to scoring. The player limits apply to selected
parts, not the total number of tracks in the chart.

For bass-only play of Freak On A Leash, assign the Bass part to your bass input and
leave Guitar, Drums, and other parts set to `Not playing`. After the bass tuning
check and count-in, gameplay shows only the bass highway. Single-part songs with a
unique input assignment can still skip the Players screen.

The optional software conversion menu still appears for incompatible score/runtime
tunings. After that choice, every bound physical string instrument must pass an
open-string tuning check in its configured tuning. Play each displayed string in
order, one at a time, holding its pitch within 15 cents for at least 0.6 seconds.
The check identifies the input, string, target note, and measured cents. Debug
keyboard instruments are software-only and skip physical tuning verification.
When readings are unreliable, `Enter` continues to the five-second count-in without
verifying tuning; use an external tuner first. `Esc` returns to Songs. Skipping the
check does not improve detection or mark the strings as verified.

Gameplay uses perspective 3D string and drum runways with bottom hit receptors,
similar to Guitar Hero and Clone Hero. The 3D targets use a three-second lookahead,
with sustain guidance extending along the runway. String targets use blocks, cymbal
and hi-hat targets use flattened cymbal meshes, kick/lane-span targets use full-width
bars, and unrecognized symbols use a deterministic generic block. Optional targets are
marked by text rather than relying on color alone. The existing 2D HUD and vocal strips
remain separate; targets map to the fixed hit line and remain visible until their tails
pass it. Each string note displays its fret number, including open-string `0`, on its
3D block. Lanes use the bound instrument's actual
string count. Drum lanes use the bound kit, with full-width kick bars. Two separate
horizontal vocal strips show pitch targets, duration bars, and lyric prompts. Parts
share available screen width; crowded lineups use two highway rows with fixed lane
geometry for the song. Resizing does not alter target timing or lane assignment.
Hits, misses, sustain results, and the review use compiled
runtime targets and their selected input slots, not track display names. Scoring
continues independently of whether a target is currently visible on its highway.

Set Up contains the following options:

| Key | Destination |
| --- | --- |
| `1` | Input setup |
| `2` | Tuner |
| `3` | Latency calibration |
| `4` | Recorder |
| `5` | Back to Home |

Each setup tool returns to Set Up when accepted or exited. Returning to Input Setup stops the current input worker before reconnecting the newly selected devices. Press `Esc` from Set Up to return Home, and press `Esc` from the live session to return Home.

### Recorder

The Recorder screen lists configured inputs. Use `Up` / `Down` and `Enter` to arm or
disarm audio inputs, then select `START RECORDING`; press `Enter` on that row again to
stop. Active recordings are mixed to a timestamped mono 16-bit WAV in `recordings/`.
MIDI percussion slots are shown but cannot be armed because they provide note events,
not an audio waveform. Leaving the Recorder screen stops and finalizes an active file.

### Developer Audio Annotation

The local developer tool in `tools/annotation.html` opens existing WAV files for
waveform inspection, playback, zooming, and manually labeled note onsets, pitches,
optional endings, and uncertainty. Save annotations as a separate JSON download;
reopen the WAV and annotation JSON to continue editing. The original WAV is not changed.

To overlay detector output, generate a report and open it in the annotation tool:

```bash
cargo run --features developer-tools --bin detector-export -- tests/recordings/open-a.wav bass > /tmp/open-a-detector.json
```

Choose `bass` (standard four-string tuning and per-string profile), `guitar`
(polyphonic profile), or `voice`. The exporter downmixes channels and uses the WAV's
sample rate. Orange markers indicate when a detector event was emitted during offline
sample-by-sample analysis, not the physical attack time or exact live callback timing.
Annotations remain independent of detector guesses. Filename and duration checks
help catch mismatches but do not prove that two WAV files have identical contents.

The comparison section matches manually marked certain notes one-to-one with detector
start events within the selected emission-delay and pitch windows. It reports precision,
recall, misses, unmatched starts, mean emission delay, and mean absolute pitch error.
Uncertain notes are excluded from recall; unmatched starts in their onset-to-end interval
(extended by the matching window) are excluded from precision. Matches to certain notes
take precedence. Confirm annotation coverage only after labeling the entire recording;
otherwise results are provisional. Export comparison saves the thresholds, labels,
detector events, and assignments together in a separate JSON file.

The matching maximizes the number of matches, with nearby candidates preferred, but
does not globally minimize timing or pitch error. Results depend on the chosen windows
and label quality; they do not automatically classify octave errors, silence, or ringing.
Offline emission delay is not hardware or end-to-end gameplay latency. MIDI capture,
verified gameplay timing, and chart timing references are not yet available.

### Chart Editor

The Editor opens a chart picker listing every chart in `charts/`.

| Key | Action |
| --- | --- |
| `Up` / `Down` | Select a chart |
| `Enter` | Open the selected chart for editing |
| `N` | Create a new chart with an empty default Strings track |
| `Esc` | Back to Home |

Once a chart is open, its track list is shown:

| Key | Action |
| --- | --- |
| `Page Up` / `Page Down` or `Up` / `Down` | Cycle the focused track (Page keys also work in score metadata) |
| `Ctrl+Page Up` / `Ctrl+Page Down` | Cycle pages of other-track timing references without changing track focus |
| `Left` / `Right` | Move the shared position by the active snap interval |
| `V` | Toggle the document-wide sheet/tab preview mode |
| `U` / `O` | Jump to the previous/next event on the focused track, including off-grid events |
| `J` | Select or cycle among notes at the current tick, replacing the current selection |
| `E` / `I` | Edit exactly one selected note or insert a new event as score JSON |
| `Ctrl+E` / `Ctrl+P` | Open Note Details for exactly one selected note, with separate Notation and Performance sections |
| `Ctrl+L` | Edit the focused track's ties, slurs, chord groups, and phrase spans |
| `Ctrl+M` | Edit score navigation markers, tempo text, and expressive spans |
| `Ctrl+Z` | Undo the last committed score edit |
| `Ctrl+Y` / `Ctrl+Shift+Z` | Redo an undone score edit |
| `Shift+Left` / `Shift+Right` | Extend a sheet/tab time-range selection by one snap step |
| `Ctrl+B` | Open the bulk-edit draft for selected notes in sheet or tab view |
| `Ctrl+C` | Copy all selected notes to the internal editor clipboard |
| `Ctrl+V` | Replace selected notes with clipboard notes starting at the earlier selection boundary; requires a selection |
| `Delete` | Remove all selected notes with tie/slur cleanup |
| `N` | Add a new track (defaults to `Strings`) |
| `X` | Remove the focused track |
| `K` | Cycle the focused track's kind (`Strings` -> `Percussion` -> `Voice`) |
| `[` / `]` | Cycle the focused track's tuning (`Strings`, from `tunings/`) or kit (`Percussion`, from `kits/`) |
| `,` / `.` | Move the focused track up/down in the list |
| `R` | Rename the focused track (type the new name, `Enter` to confirm, `Esc` to cancel) |
| `M` | Open score metadata for the chart and focused track |
| `Tab` | Cycle the shared snap interval (whole, half, quarter, eighth, sixteenth) |
| `S` | Save the chart (writes to its original file, or `charts/<slugified-title>.json` for a new chart) |
| `Esc` | Back to the chart picker |
| `Space` | Play/pause the tempo-aware metronome preview at the shared cursor |

Undo/redo retains the last 100 committed score edits for the open document, including
note placement/removal, duration changes, track edits, and score metadata. It is inactive
while a text or inspector dialog is open; applying a draft records its changes, while
canceling does not. Navigation and view settings are not undone. A new edit clears redo.
Saving keeps history, and undoing or redoing back to the saved score clears the dirty
indicator. Returning to the chart picker discards that document's history.

Other tracks appear as timing-only references showing names and note onsets, not
pitch/fret detail, and cannot edit notes. Sheet references stay directly above the
score's working area with a fixed gap; shorter pages stay bottom-aligned.
In tab view, focused editable lanes occupy the left half and vertical reference
lanes occupy the right half. Both halves share the same tick-to-height mapping,
beat guides, and playhead, so simultaneous notes line up across the divider.
Clicking reference lanes cannot insert, remove, or select focused notes.
Chords share one onset marker; rests are
omitted. Three other tracks are shown per page; `Ctrl+PageUp`/`Ctrl+PageDown` cycles
reference pages without changing the editable track, selection, or shared cursor.
Single-track charts have no reference rows. Scrolling and zoom update the overview.

`Space` or the `PLAY`/`PAUSE` toolbar control starts or pauses a metronome preview
from the shared cursor. `STOP` returns to the start of that playback pass. Clicks
follow the tempo map, including changes within measures; the time-signature
denominator sets beat spacing and each measure starts with a higher-pitched accent.
The amber tab playhead advances with playback and pages the view as needed. Scrolling
or moving the shared cursor while playing seeks the preview to that position.
Pausing leaves the cursor at the reached tick; opening an edit dialog pauses playback.
Playback stops at the last authored event, while an empty chart allows an ongoing
metronome. Preview does not modify the score or its undo history. This is click-track
audio only, not synthesized instrument-note playback, and uses the default audio
output. Click dispatch is frame-driven; after a long stalled frame, missed beats are
coalesced instead of sounding in a burst.

The `LENGTH` button cycles whole, half, quarter, eighth, and sixteenth notes. String
tracks also have a `HEAD` button cycling standard, unpitched, and harmonic noteheads.
In tab, unpitched notes are placed directly on a string as `X`; harmonic notes use the
fret picker and appear as `<fret>`. The shared `DOT`, `TRIPLET`, `REST`, and `TIE` controls
are also available. These settings carry
between sheet and tab and apply to newly placed notes. `REST` places an explicit
rest directly at the snapped time without opening a fret dialog; rests appear as
`REST` badges on the first lane and can be removed with the removal tool. `TIE`
places an implied continuation when clicking where a preceding note ends on that
string/lane (including percussion span-color lanes), without a fret dialog. It inherits
the preceding note's properties and uses the active length, dots, and triplet settings.
Tie placement takes priority over endpoint resizing; turn `TIE` off to resize a
duration by dragging its endpoint. Without a compatible predecessor, no note is placed.

In sheet view, right-click a notehead to add that note to the selection, or right-drag
a rectangle around noteheads to add multiple notes. Existing selected notes remain
selected; other notes inside the selection's time span are not automatically selected.
Right-clicking a chord member selects only that note. `Esc` clears the selection.

In either sheet or tab view, toggle `SELECT` and drag a time range. In tab view,
Shift-drag also selects; in sheet view use Ctrl+Shift-drag so Shift-click remains
available for placing sharps. Sheet ranges run horizontally; tab ranges run vertically.
Both snapped endpoints are included; selection covers every note onset in that range
on the focused track, including stacked notes and vocal phrase notes, but not rests.
Vocal tab notes appear on one pitch-name lane, without requiring a string tuning.
Shift-click extends the current range; `Shift+Left`/`Shift+Right` extends it using the
shared cursor and snap interval. Extending a sparse note selection this way selects every
note in the resulting time range. Selected sheet noteheads and tab badges have amber
outlines; sparse selections do not show a full-range outline. The selection persists when switching between sheet and tab. `Esc` clears
selection before leaving the editor, and changing tracks clears the range.

`BULK EDIT` or `Ctrl+B` opens a transactional field menu. Up/Down selects fields,
Left/Right adjusts values, and Enter activates a choice or Apply. Hovering a row with
the mouse focuses it and clicking activates it. Esc cancels.
Strings offer **Move string (preserve pitch)**, **Set string/fret**, **Transpose**,
and **Set pitch**. Move string calculates each note's fret from its existing pitch;
Set string/fret assigns the chosen string and fret to every selected note and changes
their pitches accordingly. Transpose preserves pitch intervals; Set pitch assigns
one MIDI pitch. Vocal tracks offer transpose/set-pitch, and percussion offers pieces
from the focused track's kit, including shared-lane and lane-spanning pieces.

The entire batch validates before mutation. An unplayable string mapping, out-of-range
pitch, or incomplete tie-chain pitch/piece change leaves every note untouched and the
draft open. Select the entire tie chain when changing its pitch/piece. Rhythm, IDs,
relationships, and unrelated performance hints remain intact; stale preferred-string
hints are cleared if a pitch change makes them unplayable. Each batch is one undo
step. Applied score changes and undo/redo clear the range to avoid stale selections.

Below Apply, the menu also offers **Repeats** and **Add repeat barlines** for every
instrument kind. Repeats counts extra passes — entering 1 means the section plays
2 times in total. Add repeat barlines snaps the selection outward to whole measures
and inserts chart-level `repeat_start`/`repeat_end` markers (with `times` set to
repeats + 1) around them, as one undo step. Because `structure` is chart-level, the
repeat spans every track. Selections overlapping an existing repeat span are
rejected; back-to-back repeats sharing a barline are allowed. Notes are not
modified; a slide into the note that follows the repeated section keeps its
destination hint and renders across the closing repeat barline. Playback and
gameplay still do not expand repeats (see Score navigation below).
`Ctrl+C` copies all selected notes in either view without changing the score.
`Ctrl+V` requires a destination selection, removes its selected notes, and duplicates
the copied notes with their earliest onset at the earlier selection boundary.
An empty range is a valid destination; no selection means no paste. Relative timing,
rhythm, pitch, and notation are preserved, and copied notes may extend beyond the
destination range. Unselected notes and rests remain untouched. Each replacement
is one undo step; paste clears selection but keeps the clipboard for repeated use.

Pasted notes receive fresh event/chord IDs and preserve only ties/slurs internal to
the copied group. Vocal phrase notes paste as independent notes, without duplicating
lyric text or phrase containers. Copy/paste works across tracks/documents of the same
instrument kind and chart resolution. Percussion requires matching piece names in
the destination kit; string hints that are unplayable in the destination tuning/capo
are cleared without changing pitch. Invalid pastes leave the destination untouched.
The internal clipboard lasts for the running editor session and is separate from
the system text clipboard. Dialog text editing and metadata shortcuts are unchanged.

Press `Delete` to remove every note in the active selection in either view. This
clears the range and removes ties/slurs referencing deleted notes, leaving rests and
unselected notes untouched. The entire deletion is one undo step. Without selected
notes, Delete leaves the score unchanged; dialog and metadata Delete controls are unchanged.

To move a selection, click inside its range without holding Shift or Ctrl and drag
along the time axis: horizontally in sheet view or vertically in tab view. This
also works while `SELECT` is active. The range and cyan note outlines preview the
snapped destination; notes commit together when the mouse is released. Escape
cancels a pending move without changing the score. Shift-drag retains its range
extension behavior. Movement changes time only, preserving pitch, string/piece,
duration, relative timing, and event IDs; use Bulk Edit for pitch/string changes.
Moves clamp at tick zero and reject incomplete tie chains, overlapping unselected
notes of the same pitch/piece (or rests) in the same voice/staff, timeline overflow,
and vocal notes moved outside their owning phrase. Rejected moves restore the
original selection. Successful moves are one undo step and clear the range.

In score metadata, `Up` / `Down` selects a field, `Left` / `Right` adjusts numeric and
track metadata, and `Enter` edits text fields or inserts the selected score marker or
expression at the end of the score. `Delete` removes the selected tempo text, rehearsal
mark, navigation marker, or expression. Metadata includes title, resolution, tempo, time
signature, tempo text, rehearsal marks, navigation markers, expressions, clef, key
signature, capo, tuning, kit, and descriptive vocal range. Missing event IDs are assigned
when a chart is saved; existing IDs, explicit rests, voice/staff assignments, relationships,
and performance hints are preserved. Performance hints remain separate from notation fields.
The snap interval is shared by the document and its tick positions are calculated from
resolution and the active time signature; tempo changes do not move the grid.
Mouse-wheel scrolling in sheet mode moves the shared cursor by the current navigation
snap interval: up moves left (earlier), down moves right (later), clamped at tick zero.
Sheet mode shows a staff starting at the shared position, with visible measures expanding
to fill the available window width while keeping beat spacing readable. Standard noteheads
are hollow for whole/half notes and filled for quarter/eighth/sixteenth notes.
Unpitched string notes use an X notehead and harmonics use a diamond. Notes without an
explicit notehead and with harmonic performance hints also display as diamonds. New
harmonic notes default to a natural harmonic; the performance inspector can change the
harmonic type.
Noteheads are centered on their written lines/spaces for every voice. Whole rests
hang below the fourth staff line; half rests sit above the middle line as solid blocks.
Staccato dots and tenuto dashes sit just below the up-stem noteheads. Other articulation marks stack
above the top staff line (or above high notes); marcato uses `^` while accent uses
`>`. All articulation marks render in the foreground so staff/grid lines cannot
cover them.
Natural accidentals use a drawn natural sign, and fermatas use an arch over a dot,
rather than text abbreviations. Both render above grid lines without requiring a music font.
The tablature beneath string staves uses filled green fret badges with light text
for note attacks; tied continuations use half-size green circles without fret numbers
or technique letters, while retaining their duration bars. Badges render above
the staff/grid lines. Green duration bars sit above the grid but below the
badges, keeping the fret numbers foremost. These overlays do not intercept pointer input.
Bars end at the authored note endpoint (clipped
to the visible score edge), and technique letters remain alongside the fret numbers.
Click a line or space
to place a note on the configured beat-division grid; hold `Shift` for a sharp or
`Alt` for a flat. In remove mode (`F10` or `PLACE/REMOVE`), with `REST` off, click
the visible notehead to remove that event. No accidental modifier is needed, and
removal works for ledger-line notes below the placement band and off-grid events.
For new pitches outside the sheet placement band, use the tab fret picker.
In percussion tracks, `P` or the symbol button cycles the kit's lane-bound symbols.
Each staff line is labeled with its assigned piece for the selected symbol, or `N/A`;
click an assigned line to place that piece. Separate lines below the staff place the
kit's lane-span pieces, one line per span color, independent of the selected symbol.
The clickable on-screen palette selects duration, string notehead, dots, triplets,
rests, ties, place/remove, voice, dynamics, articulations, percussion pieces, and the slur
tool. Keyboard shortcuts remain available: `F1`-`F5` for duration, `F6` for dots, `F7` for
triplets, `F8` for rests, `F9` for automatic tie placement, `F10` for place/remove, `F11` for voice,
`F12` for dynamics, `A` for articulations, and `P` for percussion symbols. When `TIE`
is enabled, placing a note connects it to a preceding note of the same pitch, voice,
and staff whose duration ends exactly at the new note's start. Dots and tuplets count
toward that duration. No match means no tie; the new note is not marked as the start
of a future tie. A tied continuation copies the preceding note's pitch spelling,
dynamics, articulations, and performance hints (including preferred string, keeping
the same string/fret in tab). It keeps its own start, length, dots, tuplets, event ID,
and chord membership. Existing notes are unchanged by toggling the tool. Percussion uses
the same rule with matching kit pieces. The inspector's **Tie to next** field remains
available for forward ties on existing notes. In tab view, tied continuations appear
as half-size green circles without fret numbers along the continuing sustain line.
The `SLIDE` toolbar tool is available in both sheet and tab views. Enable it, click
an existing pitched source note, then click a later destination note. The destination
receives the `slide` performance transition without inserting notes or changing pitch,
timing, or other guidance. A `/` appears beside its fret in both tablature displays.
The tool exits after a successful pair; Escape or toggling SLIDE off cancels the
pending pair. Slides use destination-note hints rather than slur relationships.
The staff draws a straight slide line along the notehead centreline, with a small
gap at both ends. Its source is the preceding pitched note on the same voice/staff,
preferring the same preferred string when available. Both noteheads must be visible
to draw the connector. The transition can also be edited or cleared in the Ctrl+P
performance inspector.

With the slur tool
active, click two existing pitched notes in order to link them by stable event IDs. The sheet
draws beams (including half-length secondary beamlets for isolated sixteenths next
to eighth notes), ties, slurs, tuplets, rests, clefs, key signatures, accidentals, dynamics,
with dotted short notes remaining beamed to contiguous or overlapping neighbors within
the same beat; tie connections, rests, gaps, and beat boundaries break beam groups.
Explicit stable-ID ties and the legacy tied flag prevent beams across the tied pair,
but each endpoint can still beam to neighboring notes on its other side.
Accidentals are shown only on the first note of a tie chain, not repeated on tied
continuations, including across barlines. Stored pitch and spelling remain unchanged.
When no spelling is authored, chromatic pitches use flat equivalents in flat keys
and sharp equivalents otherwise. Explicit spelling takes precedence over this fallback.
Tied continuations inherit the first note's displayed spelling so every note in the
tie stays at the same staff position, even if a continuation stores an enharmonic name.
This affects display only; authored spellings and pitches are preserved.
A key signature of `-2` means two flats, not double-flat accidentals.
It also draws
articulations, score markers, and aligned tablature from written pitches. Percussion symbols
follow kit metadata, while vocal lyrics retain syllable and melisma markings. Removal has no
undo; manual visual QA across representative multi-track charts remains recommended.
Use the `+ BARS` and `- BARS` sheet toolbar buttons to adjust note spacing (10-240 pixels per
quarter note). In either sheet or tab mode, use `DIV -` and `DIV +` to choose
1-16 placement divisions per meter beat; both views share the same saved setting
(default 4); the current division count is shown on the buttons. `1` keeps only beat guides,
while finer divisions add progressively darker grey guides and
allow syncopated note placement. Bar lines are brightest, beat lines darker, and subdivisions
fade darker without going black. Density and beat divisions are saved in user settings and
do not modify chart data.
Tab mode renders the focused track vertically with time flowing upward: the song
starts at the bottom and progresses toward the top, matching gameplay orientation.
Bar and beat
guides follow the active time signature. Unlabeled subdivision lines between beats use
the same progressively darker grey colors as the sheet view. Pointer selection and note
placement use the shared beat-division grid, including non-power-of-two divisions.
Scroll the mouse
wheel to traverse time (wheel up moves toward later ticks); the view extends to the
bottom of the window, and taller windows show
more of the song at the same note scale. Use `+` / `-` or the `ZOOM` toolbar buttons to
change tab zoom density without changing the placement grid. The `SNAP` toolbar button
cycles the legacy interval for time navigation and the resize minimum; `DIV -` / `DIV +`
control pointer placement precision in both views. Click a string to choose a fret from
the tuning-derived fret/note grid.
In place mode, a circle marks the snapped insertion position on the hovered string/lane.
Each note badge has a green duration bar extending upward to its end tick, with
a short end cap. Bars extending beyond the visible window clip at the top edge.
The `PLACE/REMOVE` toolbar toggle and `F10` work in tab mode too. In remove mode,
the outline surrounds the hovered note badge; click it to delete only that event,
without choosing a fret or percussion piece. This also works on span-color lanes.
Removal does not start a duration drag, and clicks outside the tab's vertical bounds
do not insert or remove notes. For shared
percussion lanes, use the symbol button or `P` to cycle the distinct symbols defined by
the current kit. Lane headings show the piece assigned to that symbol, or `N/A` when no
unique piece is assigned; clicking an available lane places it immediately. The separate
span-color lanes appear alongside the other lanes, one per configured `lane_span` color,
and place their assigned pieces regardless of the selected symbol. Drag a note's lower endpoint to resize it
to the snap grid, capped before the next note on that string/lane.
#### Score Relationships And Navigation

Notation and performance use keyboard field menus. Select exactly one note, for example
by right-clicking its sheet notehead or using `U` / `O` to move to an event and `J` to
select a note at that position. Then click **NOTE DETAILS** beside **BULK EDIT** or press
`Ctrl+E` / `Ctrl+P`. If multiple notes are selected, clear the selection and select one,
or use Bulk Edit. `Ctrl+L` edits relationships for the focused track; `Ctrl+M` edits
navigation across the document. These shortcuts work in either view and in metadata mode.

| Menu Key | Action |
| --- | --- |
| `Up` / `Down` | Select a field; the menu pages automatically |
| `Left` / `Right` | Cycle choices, toggle flags, or adjust numbers |
| `Enter` | Apply all note-detail changes and close |
| `F2` | Activate a field; open text/number entry or cycle a choice |
| `Delete` | Clear an optional field or reset a required field |
| `Home` / `End` | Jump to the first / last field |
| `Page Up` / `Page Down` | Move one page without switching tracks |
| `Esc` | Discard the menu draft and close |

Press `Enter` in the menu to commit the draft, or `Esc` to discard it.
While editing a text or number field, `Enter` or `Tab` accepts the value into the draft;
`Esc` cancels that field edit. Both return to the menu. Click a field to activate it.
Invalid edits stay open with an error and leave the document unchanged. Press `S` after
closing the menu to save. Existing chart warnings do not block an unrelated edit.

The Notation section offers a **Note** choice for pitched events, showing its name and MIDI
number. Choices follow the track tuning, capo and frets 0-24, or the configured vocal range
(all MIDI notes when no vocal range is set). Changing pitch clears its written spelling and
keeps the preferred string when playable, otherwise choosing the nearest playable string.
Tied notes must be changed together using bulk edit. **Notehead** selects standard, unpitched,
or harmonic for pitched notes independently of performance hints; choosing standard overrides
the automatic diamond for harmonic hints without clearing them. The section also offers note
length, dynamic, dots, voice/staff, tie, written spelling, custom tuplet counts, stem direction,
individual articulation toggles,
grace kind/slash/principal/order, and chord ID. Spelling choices are generated from
the existing MIDI pitch: choose D-flat 4 instead of C-sharp 4 without changing the sound.
Grace principals are selected from existing event IDs, not typed as JSON.
Deleting either tuplet field clears the tuplet; deleting a grace field clears the
grace setting. Use `Ctrl+L` to assign all chord members in one transaction.

To add `mf` to an existing low bass note: select it with `U` / `O`, open `Ctrl+E`,
select **Dynamic**, use `Left` / `Right` until it reads `mf`, then press `Enter`
to apply. No staff click or JSON editing is needed.

Relationships (`Ctrl+L`) replace the displayed arrays. Ties and slurs use stable
event IDs, which are shown in the event preview and full event editor. Ties require
matching pitches and contiguous timing; both relations stay within a voice/staff.
Chord members must share tick, duration, voice, and staff:

```json
{
  "ties":[{"from":"event-000001","to":"event-000003"}],
  "slurs":[],
  "chords":[{"id":"chord-a","events":["event-000001","event-000002"]}],
  "phrases":[{"start":0,"duration_ticks":3840}],
  "star_power_phrases":[]
}
```

Phrase spans edit the existing track phrases by array index, preserving their text
and notes. Additional spans create empty phrases. A span containing notes cannot
be deleted through this editor. Lyric-verse phrase notes retain their existing event
editing path. Removing chord or relation entries clears those relationships only.

Saved `performance` objects omit unset (`null`) hints and disabled (`false`) flags;
missing hint fields load as unset or false, preserving compatibility with older charts.
The Performance section offers attack, transition, palm mute, harmonic, vibrato,
bend amount/release/curve points, and trill target fields. String tracks also show
preferred string and fret choices consistent with tuning, capo, and written pitch.
Strings are displayed one-based; the saved hints remain zero-based. Changing either
guidance choice updates its counterpart. Fret is derived rather than separately stored.
Percussion tracks offer kit piece, roll/droll targets, dynamics, grace, technique,
sticking, and hi-hat choices. Choosing a roll clears droll and vice versa.
**Add bend point** appends a point; point offsets and amounts can be edited separately.
Deleting a point field removes that point; deleting a main bend field clears the bend.
**Clear all hints** clears the draft hints without removing the percussion piece.
Edits preserve hidden and unrelated hints, written pitch, and rhythm.

Relationships (`Ctrl+L`) and navigation (`Ctrl+M`) still use JSON text entry.
Navigation replaces `structure`, `tempo_text`, and `expressions` using
the existing chart schema. Edit marker ticks, repeat counts, numbered endings,
segno/coda/fine, da capo/dal segno, rehearsal labels, and expressive spans directly.
Removing an array entry removes that marker or expression. Note timing, tempo-map
entries, and time signatures are left unchanged. Press `S` after committing to save.

In the event JSON editor, use `Left` / `Right`, `Home` / `End`, `Backspace`, and `Delete`
to edit text, `Enter` to commit, or `Esc` to cancel. `Ctrl+A` clears the text. Invalid JSON
stays open for correction. Editing preserves an event's ID; insertion creates a new one.
Inserted events go into the track's main note list. There is currently no undo for removal.

Saving runs validation (unplayable notes, missing tuning/kit, unknown percussion pieces) and reports any warnings in the status line without blocking the save. Graphical tab placement is not yet implemented.

## Saved Settings

When Input Setup is accepted, Open Band saves the full list of configured instrument
slots (kind, device, tuning, detector profile). Sheet density (pixels per beat) and sheet beat
divisions are also saved here as user preferences, independently of chart files. Audio settings use CPAL device IDs
such as `alsa:...`; MIDI settings use a deterministic `midi:<index>` port key. The setup
screen shows both the friendly device name and concrete identifier. The settings file is
created in the working directory at `open-band-settings/settings.json` and is loaded on
the next launch. Environment variables remain supported as first-run defaults for the
starter slot list when no settings file exists yet.

The gameplay prototype also supports `A S D F G` as lane controls.

## Chart Format

Charts are versioned JSON songs with a shared timeline and one or more instrument tracks.
At startup, Open Band loads every `*.json` file in the working directory's `charts/`
folder in sorted filename order. Invalid files are reported and skipped. If no charts can
be loaded, the embedded starter chart is used as a fallback. The included starter chart is
`charts/open-strings.json`:

```json
{
  "version": 1,
  "title": "Open Strings Study",
  "resolution": 960,
  "tempo_map": [{ "start": 0, "bpm": 90.0 }],
  "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
  "tracks": [
    {
      "name": "Bass",
      "kind": "strings",
      "tuning": { "strings": ["B0", "E1", "A1", "D2", "G2"] },
      "notes": [
        {
          "start": 1440,
          "length": 8,
          "dots": 1,
          "note": 23,
          "performance": {
            "preferred_string": 0,
            "attack": "pluck"
          }
        }
      ]
    }
  ]
}
```

### Shared chart rules

Each track declares a `kind`: `strings`, `percussion`, or `voice`. A song can contain any
number of tracks and any combination of instrument kinds. Event positions and durations
are integer **ticks** against the chart's `resolution` (ticks per quarter note), not raw
beats. Tempo and time-signature changes are keyed by `start` ticks, with a tick-0 entry
expected.

Written tempo text and expressive score ranges are stored separately from the resolved
tempo map:

```json
"tempo_text": [{ "tick": 0, "text": "Andante", "bpm": 80.0 }],
"expressions": [
  {
    "type": "accelerando",
    "start": 0,
    "duration_ticks": 1920,
    "from_bpm": 80.0,
    "to_bpm": 120.0
  },
  { "type": "crescendo", "start": 0, "duration_ticks": 1920 }
]
```

Supported tempo expressions are `accelerando` and `ritardando`; supported dynamic
expressions are `crescendo` and `diminuendo`. Runtime tempo-curve expansion is planned for
Part C, while the score and editor preserve the written markings.

Every event uses `length` (`1`/`2`/`4`/`8`/`16` for whole, half, quarter, eighth, or
sixteenth) and may use `dots`. `tuplet` supports irregular subdivisions such as triplets:
`{ "actual": 3, "normal": 2 }` means three written events in the time of two. `tied: true`
continues the duration into the next event of the same pitch or piece; validation checks
that the next event starts at the expected end and keeps the same pitch or piece. Written
silence can be represented explicitly with `rest: true`; gaps without authored rests are
also inferred by the notation engine independently for each voice and staff. Its layout
preserves exact gap durations, authored dotted and tuplet rests, and whole-measure rests;
the editor's full notation rendering is still planned.

```json
{ "start": 960, "length": 4, "voice": 1, "staff": 1, "rest": true }
```

Events may specify `voice` and `staff` as one-based notation contexts. They default to
`voice: 1` and `staff: 1` when omitted. `chord` is an optional identifier shared by
simultaneous events for notation and editor grouping; chord members are validated to share
onset, duration, voice, and staff. `stem` may be `up`, `down`, or `auto`.

Any event may also use a shared `dynamic` (`ppp`, `pp`, `mp`, `mf`, `f`, `ff`, or `fff`)
and an `articulations` array containing `staccato`, `tenuto`, `marcato`, `accent`,
`fermata`, or `grace`.

Any track may contain `star_power_phrases`, represented as simple
`{ "start": 0, "duration_ticks": 3840 }` range markers.

Score navigation is stored at chart level in `structure`. Markers include `repeat_start`,
`repeat_end` with `times`, numbered `ending_start`/`ending_end`, `segno`, `coda`, `fine`,
`da_capo`, `dal_segno`, and `rehearsal` with a label. The editor preserves these written
markers; runtime repeat and ending expansion is deferred to Part C.

```json
{
    "version": 1,
    "title": "Star Power",
    "resolution": 960,
    "tempo_map": [{ "start": 0, "bpm": 120.0 }],
    "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
    "tracks": [{
        "name": "Bass",
        "kind": "strings",
        "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
        "notes": [],
        "star_power_phrases": [{ "start": 0, "duration_ticks": 3840 }]
    }]
}
```

### Strings

Strings tracks embed a `tuning` with ordered, low-string-first, octave-qualified open-string
notes. Any string count or tuning is supported:

```json
"tuning": { "strings": ["B0", "E1", "A1", "D2", "G2"] }
```

Use `clef` to override the inferred staff clef (`treble`, `bass`, `alto`, or `tenor`).
`key_signature` stores the number of fifths as sharps (positive) or flats (negative), from `-7` through `7`,
and its mode:

```json
"clef": "bass",
"key_signature": { "fifths": -2, "mode": "major" }
```

Pitched events use `note`, either a raw MIDI number or a readable name such as `"C4"`.
When a note name is used, its written spelling is preserved separately from the sounding
MIDI value, so `C#4` and `Db4` remain distinct notation even though both sound as MIDI 61.
MIDI-only notes have no explicit spelling and use renderer defaults. The chart system uses
the tuning and pitch to derive the playable string and fret.

String events may also describe notation and intended performance guidance:

```json
{
  "start": 1440,
  "length": 8,
  "grace": {
    "kind": "acciaccatura",
    "slash": true,
    "principal": "note-42",
    "order": 0
  },
  "note": "E2",
  "performance": {
    "preferred_string": 0,
    "attack": "pluck",
    "transition": "slide",
    "bend": { "semitones": 2.0, "release": true },
    "motion": { "kind": "trill", "target": "F#2" }
  }
}
```

- `notehead`: optional `standard`, `unpitched`, or `harmonic`. When omitted, the
  head defaults to standard, or harmonic if a harmonic performance hint is present.
  An explicit `standard` overrides the harmonic hint's automatic diamond.
  Unpitched events retain a reference `note` for staff position and string mapping;
  tab placement uses the selected open string. Current gameplay still treats that
  reference pitch as a pitched target and does not detect unpitched attacks separately.
- `performance.preferred_string`: optional zero-based preferred-string index.
- `performance.preferred_fret`: optional fret from `0` through `24`. When provided with
  `preferred_string`, the pair should produce the written pitch (the editor enforces this).
  Without a string hint, the runtime chooses the first string that can play the requested
  fret; an unusable preference falls back with a source-linked warning.
- `performance.attack`: `pluck` or `tap`; describes how the note starts.
- `performance.transition`: `hammer_on`, `pull_off`, or `slide`; describes how the note connects
  from the preceding note.
- `performance.bend`: a simple bend amount in semitones, or a time-shaped curve. Curve points use a
  normalized `offset` from `0.0` to `1.0`:

  ```json
  "bend": { "points": [
    { "offset": 0.0, "semitones": 0.0 },
    { "offset": 0.5, "semitones": 2.0 },
    { "offset": 1.0, "semitones": 0.0 }
  ] }
  ```

  The simple form may also use `semitones` and `release: true` to return toward the
  original pitch.
- `performance.motion`: currently supports `trill`, alternating the current note and its `target`.
- `stem`: optional written stem direction, `up`, `down`, or `auto`.
- `grace`: `acciaccatura` or `appoggiatura`, optionally slashed, linked to a principal event
  ID and ordered within a grace group. Grace events are pre-beat notation data and do not
  consume ordinary beat duration.

These fields preserve `note` as the event's pitch. The performance compiler resolves
string/fret preferences into runtime targets, with source-linked warnings when a preference
cannot be honored. Chart gameplay shows the resolved targets and relevant technique,
dynamic, and articulation guidance; hit matching is still based on pitch and timing rather
than technique-specific detection or scoring. The current fret/note label mode is configured
by `CHART_NOTE_DISPLAY` in `src/screens/songs/mod.rs` and supports `Fret`, `Note`, or `Both`.

Performance events may also carry selection metadata:

- `performance.difficulty`: `easy`, `medium`, `hard`, or `expert`; retained on the runtime
  event for downstream difficulty selection.
- `performance.required`: whether the event is mandatory for scoring. It defaults to
  `true`; set it to `false` for optional events.

Additional string notation/performance metadata includes:

- `grace`: `{ "kind": "acciaccatura" | "appoggiatura", "slash": true | false }`.
- Track-level `capo`: a fret number from `0` through `24`.
- `performance.harmonic`: `natural`, `artificial`, or `pinch`.
- `performance.palm_mute`: boolean.
- `performance.vibrato`: `normal`, `wide`, or `narrow`.

These fields describe the written/tab part and optional playing guidance; gameplay behavior
for these techniques is deferred.

The track-level `capo` applies to tablature display and score interpretation; it does not
alter the stored sounding pitch. Voice and staff numbers can be included alongside these fields when a track contains
independent notation voices or multiple staves:

```json
{
  "start": 960,
  "length": 8,
  "voice": 2,
  "staff": 1,
  "note": "Db4"
}
```

### Percussion

Percussion tracks embed a `kit` with a lane count and named pieces. Each piece has a
`trigger`, plus either a shared `lane` or a full-width `lane_span` color. `symbol`
distinguishes pieces sharing a lane, such as a tom and cymbal.

Percussion events reference a kit piece by name. They can also use the shared `dynamic`
and `articulations` fields described above, in addition to percussion-specific hints inside
`performance`:

```json
{ "start": 960, "length": 4, "piece": "snare",
  "performance": { "percussion_dynamics": "accent" } }
```

- `performance.percussion_dynamics`: optional kit-specific `normal`, `accent`, or `ghost`.
- `performance.lane`: optional zero-based lane override. It must be within the kit's lane
  count; lane-spanning pieces keep their full-width behavior.
- `performance.roll`: names the ending piece for a single-lane roll. The event's `piece` is the
  starting piece; using the same name describes a same-piece roll.
- `performance.droll`: names the second piece for an alternating double-lane roll between `piece` and
  `droll`.
- `performance.percussion_grace`: `flam` or `drag`.
- `performance.percussion_technique`: `buzz` or `cymbal_choke`.
- `performance.sticking`: `right` or `left`.
- `performance.hi_hat`: `open`, `closed`, or `pedal`.

The kit's `symbol` metadata determines notation roles such as tom, cymbal, hi-hat, and
cross-stick independently of gameplay lanes.

`performance.roll` and `performance.droll` are mutually exclusive and must reference pieces
in the track's kit. Invalid lane overrides fall back to the kit's lane with a warning.
Roll rendering, hit generation, and scoring are not implemented yet.

### Voice

Voice tracks may include a descriptive `vocal_range`:

```json
"vocal_range": { "low": "A2", "high": "A4" }
```

Lyrics and melody are grouped into `phrases`. Each phrase has a start tick, duration,
display text, optional `syllable` boundary (`single`, `begin`, `middle`, or `end`),
`hyphen_after`, `breath_after`, and an optional `melisma: true` marker when one syllable
spans multiple notes. Tracks may also provide `lyric_verses` with numbered verse phrases.

```json
{
  "start": 1920,
  "duration_ticks": 1920,
  "text": "Hello",
  "syllable": "single",
  "hyphen_after": false,
  "breath_after": false,
  "melisma": false,
  "notes": [
    { "start": 1920, "length": 2, "note": "C4" }
  ]
}
```

```json
"lyric_verses": [
  { "number": 1, "label": "Verse 1", "phrases": [] }
]
```

The range is descriptive only, and vocal pitch comparison against phrase targets is not
implemented yet.

Press `F3` during the live session to show or hide the input debug window. For strings
inputs, it reports the estimated frequency, nearest string, pitch, and cents offset.
The panel also reports signal level, adaptive noise floor, lane, and event count. The
noise-floor value is the detector's current estimate of the background input level.

## Input Device Configuration

Inputs are configured from `Set Up` -> `Input Setup` as a dynamic list of instrument
slots (see Device Selection controls above). Environment variables preselect devices for
the four starter slots (`Strings` x2, `Percussion`, `Voice`) shown the first time Input
Setup runs, before any settings have been saved:

```bash
BAND_HERO_GUITAR_DEVICE="USB Audio" \
BAND_HERO_BASS_DEVICE="USB Audio" \
BAND_HERO_BASS_STRINGS=5 \
BAND_HERO_VOCAL_DEVICE="Microphone" \
BAND_HERO_MIDI_DEVICE="Drum Controller" \
cargo run
```

Available variables:

- `BAND_HERO_GUITAR_DEVICE`: audio input for the first (guitar-like, polyphonic) `Strings` slot.
- `BAND_HERO_BASS_DEVICE`: audio input for the second (bass-like, per-string) `Strings` slot.
- `BAND_HERO_BASS_STRINGS`: string count for that slot; use `4` or `5`, defaults to `4`.
- `BAND_HERO_VOCAL_DEVICE`: audio input for the `Voice` slot.
- `BAND_HERO_MIDI_DEVICE`: MIDI input for the `Percussion` slot.

These only apply to the starter slots on first run; slots added or removed afterward, and
all slots once a settings file exists, are configured entirely from the Input Setup screen.
Saved device identifiers are preferred on later launches. MIDI requires an available MIDI
input port. The worker thread reports unavailable devices in the terminal and continues
with whichever inputs opened successfully.

## Tuning Library

`Strings` slots select a tuning (used for real per-string lane assignment, the live
per-string tuner, and menu navigation) from the `tunings/` directory: one JSON file per
tuning, each shaped like:

```json
{ "name": "5-String Bass (BEADG)", "strings": ["B0", "E1", "A1", "D2", "G2"] }
```

`strings` is ordered low string first, with octave-qualified note names. At startup, Open
Band loads every `*.json` file in the working directory's `tunings/` folder in sorted
filename order; invalid files are reported and skipped. If the directory is missing or
empty, four embedded defaults are used (4-string bass, 5-string bass, standard guitar,
7-string guitar). Selecting a tuning in Input Setup resolves and copies it into the saved
`InstrumentSlot`, so a saved settings file never depends on the `tunings/` directory still
existing or being unchanged. Add a new tuning by dropping another `*.json` file (any
filename) into `tunings/`.

The detector accepts quieter bass plucks than the original fixed-level gate. The bass should still be connected through an audio interface or preamp that presents a clean, non-clipped input signal; an inline amp is only needed if the hardware signal is still too weak or noisy at the interface input.

## Kit Library

`Percussion` slots select a kit (used for real MIDI-note-to-lane mapping instead of a
hardcoded table) from the `kits/` directory: one JSON file per kit, shaped like:

```json
{
  "name": "Standard Rock Kit",
  "lanes": 4,
  "pieces": [
    { "name": "kick", "trigger": "midi:36", "lane_span": "orange" },
    { "name": "snare", "trigger": "midi:38", "lane": 0, "symbol": "tom" },
    { "name": "tom1", "trigger": "midi:50", "lane": 1, "symbol": "tom" },
    { "name": "hihat", "trigger": "midi:42", "lane": 1, "symbol": "hihat" }
  ]
}
```

Each piece has a `trigger` (`midi:<note>`, the raw MIDI note number that fires it) and
either a `lane` (0-based, shared with other pieces on the same lane and distinguished by
`symbol`) or a `lane_span` color (a piece that isn't pinned to one lane, e.g. a kick).
In the editor, drum lanes 0-3 are red, yellow, blue, and green, while span lines use their
configured color. Supported span colors are `red`, `yellow`, `blue`, `green`, `orange`,
`purple`, and `violet`; unknown names use a neutral tint.
At startup, Open Band loads every `*.json` file in the working directory's `kits/` folder in
sorted filename order; invalid files are reported and skipped. If the directory is
missing or empty, an embedded "Standard Rock Kit" (kick, snare, 3 toms, hi-hat, crash,
ride across 4 lanes) is used. Selecting a kit in Input Setup resolves and copies it into
the saved `InstrumentSlot`, so a saved settings file never depends on the `kits/`
directory still existing or being unchanged. Add a new kit by dropping another `*.json`
file (any filename) into `kits/`.

## Architecture

```text
CPAL audio callbacks       MIDI callback
(guitar/bass/vocals)       (drums)
          |                    |
          +---- typed events -+
                    |
        dedicated instrument thread
                    |
          std::sync::mpsc channel
                    |
              Bevy main thread
       calibration, notes, scoring, rendering
```

Audio callbacks stay real-time safe: they downmix samples and enqueue bounded audio blocks without running DSP or blocking. The dedicated instrument worker owns onset, YIN, and FFT analysis, then sends normalized `InstrumentEvent` values to Bevy through a channel. Bevy owns the UI, state transitions, falling notes, scoring, diagnostics, and gameplay timing. The input worker is started from saved settings at launch and is safely stopped and replaced when Input Setup is confirmed.

## Source Documentation

`src/main.rs` is the crate entry point. `src/app.rs` owns Bevy app construction and system registration. `src/state.rs` owns top-level application states. `src/domain.rs` owns chart data, chart screen state, and chart UI markers. `src/audio.rs` owns pure pitch estimation and pitch-to-lane mapping. `src/detector.rs` owns stateful audio detectors. `src/input.rs` owns worker lifecycle and device callbacks. `src/settings.rs` owns persisted settings and device enumeration. `src/setup.rs` owns device selection and calibration. `src/navigation.rs` owns instrument-driven navigation. `src/chart.rs` owns chart screens. `src/menu.rs` owns Home and Set Up menus. `src/gameplay.rs` owns live-session rendering, diagnostics, note motion, and scoring. `AGENTS.md` is the concise contributor map with ownership boundaries and validation commands.

## Current Limitations

- Live-session events are generated from detected playing onsets; chart gameplay instead
  compiles saved charts into timed runtime targets and judges live input against them.
- Pitch detection uses a normalized period search and is more stable across signal levels, but it can still produce errors with heavy noise, distortion, chords, harmonics, and vocals.
- Bass lanes now choose the nearest physical string by pitch (`B-E-A-D-G` for five-string and `E-A-D-G` for four-string), but pitch alone cannot distinguish the same note played on different frets and strings.
- The per-string open-note detector that improves bass menu navigation has not been implemented for chart gameplay; fretted notes during gameplay still rely on the general YIN pitch detector.
- Guitar events still use pitch bands rather than string and fret recognition.
- Strum direction is not detected.
- Chart percussion targets route through the bound runtime kit's MIDI triggers; velocity-sensitive and technique-specific scoring are not implemented.
- Chart vocals display lyric/syllable prompts and compare detected pitch with runtime vocal targets, but microphone pitch confidence and melody guidance remain basic.
- The calibration screen displays signal activity and instrument-specific tuner feedback, and persists the selected devices, bass mode, and accepted latency result; it does not yet save gain, noise-floor, or pitch calibration values.
- Chart timing currently uses the runtime performance clock rather than audio playback. The string and percussion highway layout is still fixed and does not yet create a dynamic view for multiple parts.

## Likely Next Steps

### 1. Make calibration richer

- Measure and store each input's noise floor and gain.
- Add input latency measurement and compensation.
- Add a calibration profile for guitar, four-string bass, five-string bass, drums, and vocals.
- Persist gain, noise-floor, and pitch calibration profiles alongside the existing settings file.

### 2. Improve audio analysis

- Extend confidence-gated pitch estimation (already used for bass) to guitar and vocals.
- Extend the per-string energy tracker used for bass open-string navigation to fretted notes and chart gameplay.
- Add separate tuning ranges for guitar, four-string bass, and five-string bass.
- Detect pick attacks and sustain separately.
- Add an optional noise gate and input gain controls.
- Consider a dedicated DSP crate or worker pool once analysis becomes more expensive.

### 3. Build chart-driven gameplay — Runtime integration complete

Saved charts compile into absolute-time runtime targets for strings, percussion, and voice.
Gameplay renders and scores required targets against slot-bound live input, including
sustains, chords, slurs, lyric prompts, and configured MIDI kit triggers. Remaining work
includes audio playback as the chart clock, configurable timing windows, and technique-specific
detection/scoring.

### 4. Add instrument-specific gameplay

- Guitar: map pitch and attack to strings/frets and support tuning calibration.
- Bass: support separate four-string and five-string ranges and tunings.
- Drums: make MIDI note mappings user-configurable and support velocity-sensitive scoring.
- Vocals: add lyric display, target melody curves, pitch confidence, and microphone monitoring.
- Add an optional controller or MIDI guitar path for strum direction and fret input.

### 5. Improve the player experience

- Add profile management around the existing persistent settings file.
- Add audio playback, song loading, pause, restart, and practice mode.
- Add visual feedback for hit quality, combo, multiplier, and per-instrument score.
- Add diagnostics showing device sample rate, channel count, buffer size, and measured latency.

### 6. Test the real-time path

- Add more unit tests for pitch-to-lane mapping and MIDI drum mapping.
- Add deterministic tests for onset detection using recorded sample buffers.
- Record and replay audio input for regression testing.
- Test multiple sample formats, sample rates, buffer sizes, and disconnected devices.
- Test the Linux audio backend with the actual USB interface and microphone hardware.

#### Wanted features

- pitch shifting input. This would make a guitar tuned at a specific tuning be able to work as another, assuming all strings need the same shift.

## Development Checks

```bash
cargo check
cargo run
```

The repository has focused unit tests for pitch estimation and bass string lanes, but no automated gameplay test suite. Hardware validation requires connected audio and MIDI devices.
