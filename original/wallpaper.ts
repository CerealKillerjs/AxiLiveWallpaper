/** Desktop wallpaper shared by the client save and the agent tools. */

export const WALLPAPER_ENVIRONMENTS = [
  "auto",
  "yoake",
  "day",
  "higure",
  "night",
  "black",
  "bright",
  "coldboot1",
  "gameboot1",
  "initial_setting",
  "welcome1",
  "music_1",
] as const;

export type WallpaperEnvironment = (typeof WALLPAPER_ENVIRONMENTS)[number];

export type WallpaperMode = "fixed" | "animated" | "silk" | "aurora" | "halo" | "image";

/** A picture of one's own as wallpaper: the kinds taken and how big it may be. */
export const WALLPAPER_IMAGE_TYPES = ["image/jpeg", "image/png", "image/webp"] as const;
export const WALLPAPER_IMAGE_MAX_BYTES = 10 * 1024 * 1024;

export type FixedColors = {
  a: string;
  b: string;
  c: string;
};

export type WallpaperPrefs = {
  mode: WallpaperMode;
  fixed: FixedColors;
  month: number;
  environment: WallpaperEnvironment;
  /** Animated dust. Omitted saves follow the system default, which is off. */
  particles: boolean;
  /** Set once a picture of one's own is uploaded, and new with each one, so the desktop never shows a cached old copy. */
  imageVersion?: number;
};

/** First look for every account that has not chosen a wallpaper yet. */
export const DEFAULT_WALLPAPER: WallpaperPrefs = {
  mode: "animated",
  fixed: { a: "#1a3a5c", b: "#4a90c2", c: "#e8b4bc" },
  month: 9,
  environment: "night",
  particles: false,
};

function clone(prefs: WallpaperPrefs): WallpaperPrefs {
  return { ...prefs, fixed: { ...prefs.fixed } };
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function hex(value: unknown, fallback: string): string {
  return typeof value === "string" && /^#[0-9a-fA-F]{6}$/.test(value) ? value.toLowerCase() : fallback;
}

/** Drops anything that is not a wallpaper the desktop can paint. */
export function normalizeWallpaper(value: unknown): WallpaperPrefs {
  const next = clone(DEFAULT_WALLPAPER);
  if (!isRecord(value)) return next;
  if (
    value.mode === "fixed" ||
    value.mode === "animated" ||
    value.mode === "silk" ||
    value.mode === "aurora" ||
    value.mode === "halo" ||
    value.mode === "image"
  ) {
    next.mode = value.mode;
  }
  if (isRecord(value.fixed)) {
    next.fixed = {
      a: hex(value.fixed.a, next.fixed.a),
      b: hex(value.fixed.b, next.fixed.b),
      c: hex(value.fixed.c, next.fixed.c),
    };
  }
  if (typeof value.month === "number" && Number.isInteger(value.month) && value.month >= 1 && value.month <= 12) {
    next.month = value.month;
  }
  if (
    typeof value.environment === "string" &&
    (WALLPAPER_ENVIRONMENTS as readonly string[]).includes(value.environment)
  ) {
    next.environment = value.environment as WallpaperEnvironment;
  }
  if (value.particles === true || value.particles === false) next.particles = value.particles;
  if (typeof value.imageVersion === "number" && Number.isSafeInteger(value.imageVersion) && value.imageVersion > 0) next.imageVersion = value.imageVersion;
  return next;
}
