import { useEffect, useState } from "react";

/** "hh:mm:ss" for a duration in ms (negative → zero). */
export function formatCountdown(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${pad(Math.floor(total / 3600))}:${pad(Math.floor((total % 3600) / 60))}:${pad(total % 60)}`;
}

/** Ticks every second until `target`; calls `onDone` once when it passes. */
export default function Countdown({ target, onDone }: { target: string; onDone?: () => void }) {
  const end = new Date(target).getTime();
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, []);
  const left = end - now;
  useEffect(() => {
    if (left <= 0) onDone?.();
    // fire once per target
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [left <= 0, target]);
  return <span className="countdown">{formatCountdown(left)}</span>;
}
