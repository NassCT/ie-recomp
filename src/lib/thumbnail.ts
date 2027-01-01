import { useEffect, useRef, useState } from "react";

// A full screenshot takes about 8 MB once decoded: a hundred of them in the grid made the window
// take 3 GB. The grid shows small copies, made one at a time, for the pictures about to be seen.

const WIDTH = 640;
/** The small copies already made, by address of the picture (which changes with the file). */
const made = new Map<string, string>();
let last: Promise<unknown> = Promise.resolve();

async function shrink(src: string): Promise<string> {
  const answer = await fetch(src);
  if (!answer.ok) throw new Error(String(answer.status));
  const picture = await createImageBitmap(await answer.blob());
  try {
    if (picture.width <= WIDTH) return src;
    const canvas = document.createElement("canvas");
    canvas.width = WIDTH;
    canvas.height = Math.max(1, Math.round((picture.height * WIDTH) / picture.width));
    const draw = canvas.getContext("2d");
    if (!draw) return src;
    draw.imageSmoothingQuality = "high";
    draw.drawImage(picture, 0, 0, canvas.width, canvas.height);
    const small = await new Promise<Blob | null>((done) => canvas.toBlob(done, "image/jpeg", 0.88));
    return small ? URL.createObjectURL(small) : src;
  } finally { picture.close(); }
}

/** The small copy of `src`, or `src` itself when none can be made. Null if `wanted` says no once its turn comes. */
function thumbnail(src: string, wanted: () => boolean): Promise<string | null> {
  const turn = last.then(async () => {
    const known = made.get(src);
    if (known) return known;
    if (!wanted()) return null;
    const url = await shrink(src).catch(() => src);
    made.set(src, url);
    return url;
  });
  last = turn;
  return turn;
}

/** The address to show for a picture of the grid, once it comes near the visible part. */
export function useThumbnail(src: string | undefined) {
  const element = useRef<HTMLElement | null>(null);
  const [shown, setShown] = useState<{ src: string; url: string } | null>(null);
  const url = src ? made.get(src) ?? (shown?.src === src ? shown.url : undefined) : undefined;
  useEffect(() => {
    const el = element.current;
    if (!src || !el || made.has(src)) return;
    let near = false;
    let gone = false;
    const watch = new IntersectionObserver((entries) => {
      near = entries[entries.length - 1].isIntersecting;
      if (near) void thumbnail(src, () => near && !gone).then((small) => {
        if (small && !gone) { watch.disconnect(); setShown({ src, url: small }); }
      });
    }, { rootMargin: "300px" });
    watch.observe(el);
    return () => { gone = true; watch.disconnect(); };
  }, [src]);
  return { element, url };
}
