import { cancelMobileTransfer, onMobileTransferProgress, receiveMobileModules, type MobileTransferProgress, type MobileTransferResult } from "../data/source";

type Backend = {
  receive: (scan: boolean) => Promise<MobileTransferResult>;
  subscribe: (cb: (progress: MobileTransferProgress) => void) => Promise<() => void>;
  cancel: () => Promise<boolean>;
};

const native: Backend = { receive: receiveMobileModules, subscribe: onMobileTransferProgress, cancel: cancelMobileTransfer };

/** A single import/scan at a time. Listen before opening the native picker: its first
 *  event can arrive before the command resolves. Always remove the event listener. */
export function mobileTransfer(backend: Backend = native) {
  let active = false;
  return {
    async begin(scan: boolean, onProgress: (progress: MobileTransferProgress) => void): Promise<MobileTransferResult | null> {
      if (active) return null;
      active = true;
      let off: (() => void) | undefined;
      try {
        off = await backend.subscribe((p) => {
          if (!Number.isFinite(p.percent) || !["connect", "download", "install"].includes(p.phase)) return;
          onProgress({ ...p, percent: Math.min(100, Math.max(0, Math.round(p.percent))) });
        });
        return await backend.receive(scan);
      } finally {
        off?.();
        active = false;
      }
    },
    cancel: () => active ? backend.cancel() : Promise.resolve(false),
  };
}
