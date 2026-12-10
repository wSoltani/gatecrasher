import type { ComponentType } from "react";
import { NavLink, useParams } from "react-router";

import { Page, PageScroll } from "@/components/shell/Page";
import { PageHead, SectionTitle } from "@/components/ui/text";
import { cn } from "@/lib/cn";

import {
  AboutSection,
  AppearanceSection,
  LogsSection,
  UpdatesSection,
} from "./sections/AppSections";
import { BackupsSection } from "./sections/BackupsSection";
import { ConfigSection } from "./sections/ConfigSection";
import { GamesSection } from "./sections/GamesSection";
import { StorageSection } from "./sections/StorageSection";
import { UsageSection } from "./sections/UsageSection";
import { WorkshopSection } from "./sections/WorkshopSection";
import { SETTINGS_SECTIONS, type SettingsSection } from "./sections";

const BODIES: Record<SettingsSection, ComponentType> = {
  games: GamesSection,
  config: ConfigSection,
  workshop: WorkshopSection,
  storage: StorageSection,
  backups: BackupsSection,
  appearance: AppearanceSection,
  updates: UpdatesSection,
  usage: UsageSection,
  logs: LogsSection,
  about: AboutSection,
};

export function SettingsScreen() {
  const params = useParams();
  const section =
    SETTINGS_SECTIONS.find((each) => each.id === params.section) ?? SETTINGS_SECTIONS[0];
  const Body = BODIES[section.id];

  return (
    <Page className="gap-5">
      <PageHead title="Settings" />
      <div className="flex min-h-0 grow gap-8">
        <nav aria-label="Settings sections" className="flex w-[200px] shrink-0 flex-col gap-0.5">
          {SETTINGS_SECTIONS.map((each) => (
            <NavLink
              key={each.id}
              to={`/settings/${each.id}`}
              aria-current={each.id === section.id ? "page" : undefined}
              className={cn(
                "flex h-[34px] items-center rounded-md px-2.5 text-14 no-underline",
                each.id === section.id
                  ? "bg-selected font-medium text-fg"
                  : "text-fg-muted hover:bg-hover",
              )}
            >
              <span className="cap">{each.label}</span>
            </NavLink>
          ))}
        </nav>
        <PageScroll className="mr-0 -ml-1.5 pr-5 pl-1.5">
          <section className="flex max-w-[760px] flex-col gap-5">
            <SectionTitle>{section.label}</SectionTitle>
            <Body />
          </section>
        </PageScroll>
      </div>
    </Page>
  );
}
