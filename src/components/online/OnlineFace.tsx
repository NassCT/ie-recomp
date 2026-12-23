// The picture of an online character (roadmap 5.2), the same wherever it is named: the portrait of
// the game's character it looks like, or the made-to-measure one. Both are drawn at run time from
// the player's own cartridge (src-tauri/src/avatar.rs): the launcher holds no game art. Without
// that cartridge, the first letter of the name stands in.
import { useEffect, useState } from "react";
import { avatarPreview, lookFaces, type LookFace, type OnlineAvatar } from "../../lib/cloud";

/** What was drawn, by cartridge (portraits) and by cartridge and avatar; what could not be is asked again. */
const drawn = new Map<string, Promise<LookFace[] | string>>();
function once<T extends LookFace[] | string>(key: string, draw: () => Promise<T>): Promise<T> {
  const known = drawn.get(key) as Promise<T> | undefined;
  if (known) return known;
  const asked = draw().then((r) => { if (!r.length) drawn.delete(key); return r; }, (e) => { drawn.delete(key); throw e; });
  drawn.set(key, asked);
  return asked;
}

/** The portraits of the looks, by look; empty until they are read, or without a cartridge. */
export function useLookFaces(cartridge: string): Map<number, string> {
  const [faces, setFaces] = useState<Map<number, string>>(new Map());
  useEffect(() => {
    let alive = true;
    once(cartridge, () => lookFaces(cartridge)).then((l) => { if (alive) setFaces(new Map(l.map((f) => [f.look, f.picture]))); }).catch(() => {});
    return () => { alive = false; };
  }, [cartridge]);
  return faces;
}

/** A made-to-measure character facing the screen; null while it is drawn, or when it cannot be. */
function useAvatarPicture(cartridge: string, avatar: OnlineAvatar | null | undefined): string | null {
  const [src, setSrc] = useState<string | null>(null);
  const key = avatar ? JSON.stringify(avatar) : "";
  useEffect(() => {
    setSrc(null);
    if (!key) return;
    let alive = true;
    once(`${cartridge} ${key}`, async () => (await avatarPreview(cartridge, JSON.parse(key) as OnlineAvatar))?.standing[4] ?? "")
      .then((s) => { if (alive) setSrc(s || null); }).catch(() => {});
    return () => { alive = false; };
  }, [cartridge, key]);
  return src;
}

/** `cartridge`: the player's own, launched or not, that the picture is drawn from. */
export function Face({ cartridge, name, look, avatar, size = "sm" }: {
  cartridge: string; name: string;
  /** Unknown from an older server: the letter is shown. */
  look?: number | null; avatar?: OnlineAvatar | null; size?: "sm" | "lg";
}) {
  const portraits = useLookFaces(cartridge);
  const made = useAvatarPicture(cartridge, avatar);
  const src = made ?? (look != null ? portraits.get(look) : undefined);
  return (
    <span className={`mp-face ${size}${made ? " is-made" : ""}`} aria-hidden="true">
      {src ? <img src={src} alt="" /> : [...name.trim()][0]?.toUpperCase()}
    </span>
  );
}
