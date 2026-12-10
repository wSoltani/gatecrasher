import { CheckCircle, Warning } from "@phosphor-icons/react";
import { Link } from "react-router";

import { useLibrary } from "@/app/library";
import { Dot } from "@/components/ui/badges";
import { Skeleton } from "@/components/ui/surfaces";
import { LaunchButton } from "@/features/launch/LaunchButton";
import { plural } from "@/lib/format";

function StatusLine() {
  const { data: library } = useLibrary();
  if (!library) return <Skeleton className="h-3.5 w-72" />;

  const on = library.mods.filter((mod) => mod.enabled).length;
  const problems = library.findings.filter((finding) => !finding.ignored).length;
  const profile = library.profile.name === "Default" ? "Default profile" : library.profile.name;

  return (
    <div className="flex min-w-0 items-center gap-2.5 text-14 leading-none text-fg-2" role="status">
      <span className="cap-truncate font-medium text-fg">{profile}</span>
      <Dot />
      <span className="shrink-0 cap">
        {on} of {plural(library.mods.length, "mod")} on
      </span>
      <Dot />
      {problems > 0 ? (
        <Link
          to="/checks"
          className="flex h-7 shrink-0 items-center gap-[5px] font-medium text-fg hover:underline"
        >
          <Warning size={16} weight="fill" className="shrink-0 text-warn" />
          <span className="cap">{plural(problems, "problem")}</span>
        </Link>
      ) : (
        <span className="flex shrink-0 items-center gap-[5px]">
          <CheckCircle size={16} className="shrink-0 text-accent" />
          <span className="cap">No problems</span>
        </span>
      )}
    </div>
  );
}

export function TopBar() {
  return (
    <header className="flex h-14 shrink-0 items-center justify-between gap-4 border-b border-line px-5">
      <StatusLine />
      <LaunchButton />
    </header>
  );
}
