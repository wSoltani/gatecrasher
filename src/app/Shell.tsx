import { Outlet } from "react-router";

import { useCoreEvents, useUpdateCheck } from "@/app/events";
import { useUsageReport } from "@/app/usage";
import { CommandPalette } from "@/components/shell/CommandPalette";
import { DropOverlay } from "@/components/shell/DropOverlay";
import { GameBars } from "@/components/shell/GameBars";
import { Sidebar } from "@/components/shell/Sidebar";
import { StatusBar } from "@/components/shell/StatusBar";
import { TopBar } from "@/components/shell/TopBar";
import { UpdateDialog } from "@/components/shell/UpdateDialog";
import { PatchOfferDialog } from "@/features/checks/PatchOfferDialog";
import { InstallDialog } from "@/features/install/InstallDialog";
import { UsageNotice } from "@/features/usage/UsageNotice";

export function Shell() {
  useCoreEvents();
  useUpdateCheck();
  useUsageReport();

  return (
    <div className="flex h-full flex-col overflow-hidden bg-canvas">
      <div className="flex min-h-0 grow">
        <Sidebar />
        <div className="flex min-w-0 flex-1 flex-col">
          <TopBar />
          <GameBars />
          <UsageNotice />
          <div className="relative flex min-h-0 grow">
            <Outlet />
          </div>
        </div>
      </div>
      <StatusBar />
      <DropOverlay />
      <InstallDialog />
      <PatchOfferDialog />
      <CommandPalette />
      <UpdateDialog />
    </div>
  );
}
