import { ArrowCircleUp } from "@phosphor-icons/react";

import { useApp, useGame } from "@/app/context";
import { useUi } from "@/app/store";

export function StatusBar() {
  const { version } = useApp();
  const game = useGame();
  const update = useUi((state) => state.update);
  const setUpdateOpen = useUi((state) => state.setUpdateOpen);
  const file = game.writeMethod === "user" ? "XComModOptions.ini" : "DefaultModOptions.ini";

  return (
    <footer className="flex h-7 shrink-0 items-center gap-2.5 border-t border-line bg-sidebar px-3.5 text-12 leading-none text-fg-faint">
      <span className="cap">Writes to {file}</span>
      <span className="ml-auto flex items-center gap-2">
        {update && (
          <button
            type="button"
            onClick={() => setUpdateOpen(true)}
            className="flex h-6 items-center gap-1.5 rounded-sm border-0 bg-transparent px-1.5 leading-none font-medium text-link hover:bg-raised"
          >
            <ArrowCircleUp size={14} className="shrink-0" />
            <span className="cap">Update ready, restart to install</span>
          </button>
        )}
        <span className="cap">v{version}</span>
      </span>
    </footer>
  );
}
