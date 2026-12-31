import { useEffect, useRef } from "react";
import { advancePs3Clock } from "./xmb/clock";
import { evaluatePs3Frame } from "./xmb/evaluate";
import { parsePs3WaveParams } from "./xmb/parse";
import { createPs3Renderer, type Ps3Renderer } from "./xmb/renderer";
import type { Ps3EnvironmentId, Ps3WaveParams } from "./xmb/types";
import type { WallpaperEnvironment } from "./prefs";

type Props = {
  month: number;
  environment: WallpaperEnvironment;
  /** When false, the ribbon stays and the dust layer is skipped. */
  particles: boolean;
  /** 0 keeps the entrance mask. 1 hides the ribbon with the same right-to-left sweep. */
  exitRef?: { readonly current: number };
  /** Live boot sweep, 0 = hidden on the left, 1 = the wallpaper is fully in. */
  revealRef?: { readonly current: number };
  /** 1 while the plate should fade toward the halo sky instead of black. */
  sinkRef?: { readonly current: number };
  /** Plate opacity. 0 = black, 1 = the background color is fully in. */
  plateRef?: { readonly current: number };
};

/**
 * Full-bleed PS3 XMB wave. Color comes from the month plate and the
 * time-of-day override; the ribbon keeps playing behind the windows.
 */
export function XmbWallpaper({ month, environment, particles, revealRef, plateRef, exitRef, sinkRef }: Props) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const lookRef = useRef({ month, environment, particles });
  const revealSource = useRef(revealRef);
  const plateSource = useRef(plateRef);
  const exitSource = useRef(exitRef);
  const sinkSource = useRef(sinkRef);
  lookRef.current = { month, environment, particles };
  revealSource.current = revealRef;
  plateSource.current = plateRef;
  exitSource.current = exitRef;
  sinkSource.current = sinkRef;

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    let gl: WebGL2RenderingContext | null = null;
    try {
      // Opaque buffer: the ribbon stays softly blended over the gradient inside
      // the canvas. A transparent canvas would let the page gradient through
      // those pixels once the boot background stops being black.
      gl = canvas.getContext("webgl2", { alpha: false, premultipliedAlpha: false });
    } catch {
      /* jsdom and some browsers have no WebGL2; the fixed gradient remains. */
      return;
    }
    if (!gl) return;

    let stopped = false;
    let frameId = 0;
    let renderer: Ps3Renderer | null = null;

    const resize = () => {
      renderer?.resize(canvas.clientWidth, canvas.clientHeight, window.devicePixelRatio || 1);
    };

    const boot = async () => {
      const response = await fetch("/wave-params-ps3.json");
      if (!response.ok || stopped) return;
      const params = parsePs3WaveParams(JSON.parse(await response.text()) as unknown);
      if (stopped) return;
      renderer = createPs3Renderer(gl);
      resize();
      paint(renderer, params);
    };

    const paint = (active: Ps3Renderer, params: Ps3WaveParams) => {
      let t = 0;
      let last = performance.now();
      const tick = (now: number) => {
        if (stopped) return;
        const dt = Math.min(0.1, (now - last) / 1000);
        last = now;
        t = advancePs3Clock(t, dt, 1);
        const look = lookRef.current;
        const hour = new Date().getHours() + new Date().getMinutes() / 60;
        const env: Ps3EnvironmentId | undefined = look.environment === "auto" ? undefined : look.environment;
        const reveal = revealSource.current?.current ?? 1;
        const plate = plateSource.current?.current ?? 1;
        const exit = (exitSource.current?.current ?? 0) > 0.5;
        const sink = (sinkSource.current?.current ?? 0) > 0.5;
        active.draw(
          evaluatePs3Frame(t, look.month, hour, params, env),
          t,
          false,
          reveal,
          look.particles,
          plate,
          exit,
          sink,
        );
        frameId = window.requestAnimationFrame(tick);
      };
      frameId = window.requestAnimationFrame(tick);
    };

    window.addEventListener("resize", resize);
    void boot().catch(() => {
      /* The fixed gradient stays visible when the wave cannot start. */
    });

    return () => {
      stopped = true;
      window.cancelAnimationFrame(frameId);
      window.removeEventListener("resize", resize);
    };
  }, []);

  return <canvas ref={canvasRef} className="wallpaper-xmb" aria-hidden="true" />;
}
