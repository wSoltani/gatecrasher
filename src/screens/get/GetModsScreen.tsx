import { ArrowSquareOut, FileZip, FolderOpen } from "@phosphor-icons/react";
import { Navigate, useNavigate, useParams } from "react-router";

import { showError } from "@/app/library";
import { Page } from "@/components/shell/Page";
import { Button } from "@/components/ui/button";
import { DropArea, Panel } from "@/components/ui/surfaces";
import { TabPanel, Tabs } from "@/components/ui/tabs";
import { PageHead, SectionTitle, Text } from "@/components/ui/text";
import { pickArchive, pickModFolder } from "@/features/install/pick";
import { NEXUS_URL, openUrl } from "@/lib/links";

import { CoreModsTab } from "./CoreModsTab";
import { GET_TABS, type GetTab } from "./tabs";
import { WorkshopTab } from "./WorkshopTab";

function NexusTab() {
  return (
    <div className="flex max-w-[760px] flex-col gap-4">
      <Panel className="flex items-center gap-4 py-[18px]">
        <div className="flex grow flex-col gap-1">
          <SectionTitle>1. Download the mod on Nexus</SectionTitle>
          <Text tone="muted">
            Find the mod on nexusmods.com in your browser and download its zip from the Files tab.
          </Text>
        </div>
        <Button
          variant="primary"
          icon={ArrowSquareOut}
          onClick={() => openUrl(NEXUS_URL).catch(showError)}
        >
          Browse on Nexus
        </Button>
      </Panel>
      <Panel className="flex flex-col gap-3.5 py-[18px]">
        <SectionTitle>2. Import the zip</SectionTitle>
        <DropArea
          className="min-h-[220px]"
          title="Drop the zip here"
          description="Or choose it from where your browser saved it"
        >
          <Button icon={FileZip} onClick={() => void pickArchive("nexus")}>
            Choose zip
          </Button>
        </DropArea>
      </Panel>
    </div>
  );
}

function FromFileTab() {
  return (
    <DropArea
      className="min-h-[300px] max-w-[760px]"
      title="Drop a mod archive or folder here"
      description=".zip, .7z, .rar or a folder with a .XComMod file"
    >
      <Button icon={FileZip} onClick={() => void pickArchive()}>
        Choose file
      </Button>
      <Button icon={FolderOpen} onClick={() => void pickModFolder()}>
        Choose folder
      </Button>
    </DropArea>
  );
}

const isTab = (value: string | undefined): value is GetTab =>
  GET_TABS.some((tab) => tab.value === value);

export function GetModsScreen() {
  const { tab } = useParams();
  const navigate = useNavigate();

  if (!isTab(tab)) return <Navigate to="/get/workshop" replace />;

  return (
    <Page>
      <PageHead title="Get mods" />
      <Tabs
        value={tab}
        onValueChange={(next) => void navigate(`/get/${next}`)}
        items={GET_TABS}
        className="grow gap-4"
      >
        <TabPanel value="workshop" className="flex flex-col">
          <WorkshopTab />
        </TabPanel>
        <TabPanel value="nexus" className="-mx-2 overflow-y-auto px-2">
          <NexusTab />
        </TabPanel>
        <TabPanel value="core" className="-mx-2 overflow-y-auto px-2">
          <CoreModsTab />
        </TabPanel>
        <TabPanel value="file">
          <FromFileTab />
        </TabPanel>
      </Tabs>
    </Page>
  );
}
