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
