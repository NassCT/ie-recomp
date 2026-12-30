import { useEffect, useRef, useState } from "react";
import { isMobileLauncher, type MobileTransferProgress, type MobileTransferResult } from "../data/source";
import { mobileTransfer } from "../lib/mobileTransfer";

type TransferState = {
  scan: boolean; progress: MobileTransferProgress | null; cancelling: boolean; cancelError: string | null;
};

export function useMobileTransfer(onRefresh: () => void) {
  const [available, setAvailable] = useState(false);
  const [active, setActive] = useState<TransferState | null>(null);
  const [result, setResult] = useState<MobileTransferResult | null>(null);
  const [transfer] = useState(mobileTransfer);
  const busy = useRef(false);
  const stopping = useRef(false);
  const generation = useRef(0);

  useEffect(() => {
    let alive = true;
    isMobileLauncher().then((yes) => { if (alive) setAvailable(yes); }).catch(() => {});
    return () => { alive = false; };
  }, []);

  const begin = async (scan: boolean) => {
    if (!available || busy.current) return;
    busy.current = true;
    const job = ++generation.current;
    setActive({ scan, progress: null, cancelling: false, cancelError: null });
    setResult(null);
    try {
      const received = await transfer.begin(scan, (p) => setActive((a) => generation.current === job && a ? { ...a, progress: p } : a));
      if (generation.current === job && received) setResult(received);
    } catch (e) {
      if (generation.current === job) setResult({ installed: [], errors: [e instanceof Error ? e.message : String(e)], cancelled: false });
    } finally {
      // Even if some files failed, another may have installed successfully.
      try { onRefresh(); } finally {
        if (generation.current === job) { busy.current = false; stopping.current = false; setActive(null); }
      }
    }
  };

  const cancel = async () => {
    if (!busy.current || stopping.current) return;
    const job = generation.current;
    stopping.current = true;
    setActive((a) => a ? { ...a, cancelling: true, cancelError: null } : a);
    let cancelError: string | null = null;
    try {
      if (!(await transfer.cancel())) cancelError = "";
    } catch (e) { cancelError = e instanceof Error ? e.message : String(e); }
    finally {
      if (cancelError !== null && generation.current === job && busy.current) {
        setActive((a) => generation.current === job && a ? { ...a, cancelling: false, cancelError } : a);
        stopping.current = false;
      }
    }
  };

  return { available, active, result, begin, cancel, dismiss: () => setResult(null) };
}
