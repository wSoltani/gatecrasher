import markUrl from "@/assets/gatecrasher-icon.svg";

/** The image is square with empty sides; the margin pulls them in so the shield meets the layout edges. */
export function Mark({ size }: { size: number }) {
  return (
    <img
      src={markUrl}
      alt=""
      width={size}
      height={size}
      draggable={false}
      className="shrink-0"
      style={{ marginInline: (size * -2) / 15 }}
    />
  );
}

export function Logo() {
  return (
    <div className="flex h-8 items-center gap-2.5 px-1.5">
      <Mark size={30} />
      <span className="cap font-display text-20 leading-none font-bold tracking-[0.01em] text-fg">
        Gatecrasher
      </span>
    </div>
  );
}
