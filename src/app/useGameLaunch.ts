import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { gameLaunchStatus } from "../data/source";
import { inTauri } from "../lib/backend";
import { GAME_STARTED } from "../lib/cloud";
import { gameLaunchLifecycle, type LaunchPhase } from "../lib/gameLaunch";

/** Subscribe before reconciling and recheck when the native window returns,
 * including a recreated Android WebView. No local startup timer guesses. */
export function useGameLaunch(onClosed: (fresh: string | null, edition?: string) => void) {
  const closeRef = useRef(onClosed);
  closeRef.current = onClosed;
  const [phase, setPhase] = useState<LaunchPhase>(inTauri ? "checking" : "idle");
  const [lifecycle] = useState(() => gameLaunchLifecycle({
    native: inTauri, read: gameLaunchStatus, publish: setPhase,
    closed: (fresh, edition) => closeRef.current(fresh, edition),
  }));
  useEffect(() => {
    lifecycle.attach();
    let alive = true;
    const off: Array<() => void> = [];
    const read = () => { if (alive) void lifecycle.reconcile(); };
    const visible = () => { if (document.visibilityState === "visible") read(); };
    window.addEventListener("focus", read);
    const remoteAccepted = () => { if (alive) void lifecycle.remoteAccepted(); };
    window.addEventListener(GAME_STARTED, remoteAccepted);
    document.addEventListener("visibilitychange", visible);
    if (inTauri) {
      void Promise.allSettled(["game-launch-status", "game-exited"].map((event) =>
        listen(event, read).then((unlisten) => { if (alive) off.push(unlisten); else unlisten(); })
      )).then(read);
    } else read();
    return () => {
      alive = false;
      lifecycle.detach();
      off.forEach((f) => f());
      window.removeEventListener("focus", read);
      window.removeEventListener(GAME_STARTED, remoteAccepted);
      document.removeEventListener("visibilitychange", visible);
    };
  }, [lifecycle]);
  return { phase, lifecycle };
}
