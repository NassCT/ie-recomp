import { useEffect } from "react";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { inTauri } from "./backend";

// The launcher's music: the game's own tracks, decoded one at a time from the player's cartridge
// (src-tauri/src/music.rs) and played through the asset protocol. The title theme first, then
// the next tracks in turn. Silent while the game runs, when the music button is off, or without
// a cartridge. In the browser (development), nothing plays.

type Track = { index: number; count: number; path: string };

const VOLUME = 0.35;

/** One player for the whole launcher. */
const player = {
  audio: null as HTMLAudioElement | null,
  on: false,
  index: 0,
  loading: false,

  element(): HTMLAudioElement {
    if (!this.audio) {
      this.audio = new Audio();
      this.audio.volume = VOLUME;
      this.audio.onended = () => { this.index += 1; void this.load(); };
    }
    return this.audio;
  },

  /** Decodes track `index` and plays it if the music is on. */
  async load() {
    if (this.loading) return;
    this.loading = true;
    try {
      const t = await invoke<Track | null>("music_track", { index: this.index });
      if (!t) return;
      this.index = t.index;
      const a = this.element();
      a.src = convertFileSrc(t.path);
      if (this.on) await this.start();
    } catch {
      // No music (unreadable cartridge): the launcher stays silent.
    } finally {
      this.loading = false;
    }
  },

  /** Plays; if the web view wants a click first, plays on the first click. */
  async start() {
    const a = this.element();
    try {
      await a.play();
    } catch {
      window.addEventListener("pointerdown", () => { if (this.on) void a.play().catch(() => {}); }, { once: true });
    }
  },

  set(on: boolean) {
    this.on = on;
    const a = this.element();
    if (!on) a.pause();
    else if (a.getAttribute("src")) void this.start();
    else void this.load();
  },
};

if (inTauri) {
  // Once the game is prepared the cartridge is there: start if nothing was playing.
  void listen("prepare-done", () => { if (player.on && !player.audio?.getAttribute("src")) void player.load(); });
}

/** Plays the launcher's music while `on` is true. */
export function useMusic(on: boolean) {
  useEffect(() => { if (inTauri) player.set(on); }, [on]);
}
