/**
 * Boot order, one beat after another:
 * 1. The XMB plate fades in.
 * 2. A short pause, so the logo does not appear under the page load.
 * 3. The logo fades in.
 * 4. A short pause.
 * 5. The arc sweeps in.
 * 6. A short pause.
 * 7. The logo fades out, and the desktop is revealed.
 */

/** Opacity fade of the XMB background color, before the logo sequence. */
export const BG_FADE_MS = 450;

/** Blank time before the logo, so it does not appear under the page load. */
export const LOGO_LEAD_MS = 280;

/** Logo fade-in starts once the plate is in and the lead has elapsed. */
export const LOGO_START_MS = BG_FADE_MS + LOGO_LEAD_MS;

/** Logo fade-in. Nothing else moves during this beat. */
export const LOGO_IN_MS = 650;

/** Stillness between the logo and the line, and again after the line. */
export const PAUSE_MS = 280;

/** How long the arc takes to sweep in from the right. */
export const LINE_MS = 2400;

/** Logo fade-out. The desktop appears when this beat ends. */
export const LOGO_OUT_MS = 650;

/** Arc stays hidden through the plate fade, the lead, the logo fade-in, and the pause after it. */
export const LINE_START_MS = LOGO_START_MS + LOGO_IN_MS + PAUSE_MS;

/** Arc is fully open. The second pause begins. */
export const LINE_END_MS = LINE_START_MS + LINE_MS;

/** Logo starts leaving only after the line has settled. */
export const LOGO_OUT_START_MS = LINE_END_MS + PAUSE_MS;

/** Boot ends when the logo fade-out finishes. */
export const INTRO_MS = LOGO_OUT_START_MS + LOGO_OUT_MS;

/** Plate opacity. 0 at the first frame, 1 when the background fade ends. */
export function introPlate(elapsedMs: number): number {
  const t = Math.min(1, Math.max(0, elapsedMs / BG_FADE_MS));
  return t * t * (3 - 2 * t);
}

/** Smoothstep used by the boot sweep. 0 before the line, 1 once the line has arrived. */
export function introReveal(elapsedMs: number): number {
  const t = Math.min(1, Math.max(0, (elapsedMs - LINE_START_MS) / LINE_MS));
  return t * t * t * (t * (t * 6 - 15) + 10);
}
