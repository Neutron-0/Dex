# Cyber Cat — character & animation reference

Dex's visible identity is the **Cyber Cat**: a white pixel-art robot cat
supplied in `refrences/art/cybercat/assets/` (19 pre-animated GIFs, 320×320,
transparent background). The copy shipped in the app lives in
`src/assets/cybercat/` with **blue/cyan/violet accents recoloured to orange**
(eyes, ear stripes, chest core, paw/tail accents). Frames, frame counts and
original frame timings (100 ms ≈ 10 fps) are unchanged — animation speed is
the artwork's own, verified by a regression test.

The boot copy is `public/dex-boot-cat.gif` (the idle clip) so the transparent
pet window paints the character immediately, before the JS bundle boots.

## Where every clip appears

- **Desktop pet** (`widget` window): full-size pack, state-driven
  (`src/features/pet/cyberCatState.ts` → `cyberCatAssets.ts`).
- **Sidebar** (main window): mini pack, same state logic, compact clips.
- **Desktop pet mini toggle**: cat-icon button in the pet toolbar switches
  the desktop pet between full and mini packs.
- **Settings gallery**: Settings → bottom card *"Cyber Cat animation pack
  (19 clips)"* renders every clip with its name and trigger.

## Clip catalogue — what each GIF depicts and when Dex plays it

### Full-size pack

| Clip | What it shows | Plays when |
|---|---|---|
| `cybercat-idle.gif` | standing, gentle idle | default resting state |
| `cybercat-thinking.gif` | "?" above head, pondering | voice routing/transcribing; task just received |
| `cybercat-conducting.gif` | baton orchestration, sparkles | task planning (from receipt through the planner call) |
| `cybercat-working.gif` | typing on a laptop | executing a short/single-step task |
| `cybercat-juggling.gif` | juggling a ball overhead | executing a 2-step task, or any execution running ≥6s |
| `cybercat-building.gif` | wrench repair work, sparks | executing 3+ steps, executing ≥20s, or replanning after a failed step |
| `cybercat-carrying.gif` | carrying a cardboard box | between steps (result handoff); briefly right after completion |
| `cybercat-sweeping.gif` | sweeping the floor with a broom | right after a cancellation (cleanup beat, ~4s) |
| `cybercat-notification.gif` | bell ringing overhead | listening for voice; waiting for approval |
| `cybercat-happy.gif` | arms-up celebration, sparkles | speaking the response; celebrating completion |
| `cybercat-error.gif` | "!" alert overhead | task failed / error mood |
| `cybercat-annoying.gif` | arms crossed, grumpy | pet poked 3× within ~2.5s (3.5s clip) |
| `cybercat-dragging.gif` | hanging from the drag rope | while the pet window is being dragged |
| `cybercat-sleeping.gif` | curled up asleep, "z" | no interaction for 30s |

### Mini pack (compact variants, same triggers)

| Clip | Plays when |
|---|---|
| `cybercat-mini-idle.gif` | mini resting state |
| `cybercat-mini-working.gif` | mini thinking/working/planning/executing |
| `cybercat-mini-alert.gif` | mini listening / approval / error ("!" peek) |
| `cybercat-mini-happy.gif` | mini speaking / completed (hearts) |
| `cybercat-mini-sleeping.gif` | mini idle 30s |

## State resolution rules

`resolveCyberCatState` (pure, unit-tested) maps the real assistant stores —
voice state, execution status/step counts, pet mood, TTS speaking, dragging,
idle time — onto one clip. Priority order:

1. `dragging` — physical interaction always wins.
2. `error` — anything failed.
3. `annoyed` — poke streak.
4. `approval` (notification clip) — someone must look at Dex.
5. `sweeping` — post-cancel cleanup beat.
6. `building` — replanning (repair).
7. `carrying` — verifying / between-step handoff / just-completed beat.
8. `conducting` — planning window.
9. Executing tiers — `carrying` between steps, else `building`
   (≥3 steps or ≥20s), `juggling` (≥2 steps or ≥6s), else `working`.
10. Voice/execution thinking — routing/transcribing.
11. `listening` (notification), `speaking` (happy), `happy` (completed),
    `sleeping` (idle ≥30s), else `idle`.

Work-phase clips hold for a minimum of ~1.2s on screen (`PetCanvas`
dwell), so fast phases (planning, first step) are actually seen during
quick executions. Reactive states (dragging, listening, error, approval,
annoyed, sweeping) switch immediately. All clips are preloaded once at
mount, so state swaps are instant with no reload flicker.

Note: the pack has no dedicated talking clip — speaking reuses `happy`
(the supplied theme maps its "attention" state to `happy.gif`), and
listening uses `notification`. Every other state is a 1:1 clip.

## Edge & taskbar physics

The pet reacts to where it sits on screen (`FloatingWidget` polls the
window rect against the monitor work area every 2s):

- **Side peek (left/right edges):** docked against a vertical edge, the
  idle/thinking/listening poses switch to the `mini-alert` peeking clip,
  shifted toward the edge and **facing inward** (away from the edge it
  clings to — mirrored on the left edge, native on the right).
- **Magnetic snap:** ending a drag within 24px of any work-area edge snaps
  the window flush against that edge.
- **Taskbar sleep:** when the sleeping clip starts, the window glides to
  rest on the bottom of the work area (taskbar) — the cat sleeps on the
  taskbar rather than floating mid-screen. It stays docked there until
  moved again.
- **Bottom settle:** at the bottom edge the sleeping pose shifts down
  slightly onto the taskbar.

## Interaction summary

- **Click/tap pet** — start/stop voice assistant (or open dashboard when
  approval is waiting).
- **Drag pet** — move it; position persists (`pet_window_position`).
- **Poke 3× quickly** — annoyed clip.
- **Toolbar** (hover): assistant/dictation mode, mini toggle, mic,
  dashboard, settings, hide.
- **Leave it alone 30s** — sleeping clip.

## Verification

- Frontend tests assert: every filename from
  `refrences/art/cybercat/assets/` is imported in
  `src/assets/cybercat/`; the gallery lists all 19; first-frame delays stay
  ≥90ms (no speed-up); state mapping per clip.
- Live-verified in the running app (CDP state tour): idle, dragging,
  listening, thinking, conducting, working, juggling, building, carrying,
  speaking, happy, sweeping, error, annoyed, sleeping — plus mini variants
  in the sidebar and all 19 in the Settings gallery.
