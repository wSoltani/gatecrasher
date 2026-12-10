import { ArrowSquareOut, Copy, FileText } from "@phosphor-icons/react";
import { useMutation } from "@tanstack/react-query";

import { useApp } from "@/app/context";
import { showError } from "@/app/library";
import { useUi } from "@/app/store";
import { Button } from "@/components/ui/button";
import { Radio, RadioGroup } from "@/components/ui/choice";
import { Switch } from "@/components/ui/switch";
import { Mono } from "@/components/ui/text";
import { toast } from "@/components/ui/toast";
import { errorText } from "@/lib/copy";
import { time } from "@/lib/format";
import { call, reportOf } from "@/lib/ipc";
import { ISSUES_URL, LICENCE_URL, openUrl, REPO_URL } from "@/lib/links";
import type { Channel, Theme } from "@/lib/types";

import { Group, Row } from "../parts";

export function AppearanceSection() {
  const { settings, saveSettings } = useApp();
  return (
    <Group title="Theme">
      <RadioGroup<Theme>
        label="Theme"
        value={settings.theme}
        onValueChange={(theme) => void saveSettings({ theme })}
      >
        <Radio value="dark" label="Dark" />
        <Radio value="light" label="Light" />
        <Radio value="system" label="Match system" />
      </RadioGroup>
    </Group>
  );
}

export function UpdatesSection() {
  const { settings, saveSettings, version } = useApp();
  const setUpdate = useUi((state) => state.setUpdate);
  const setUpdateOpen = useUi((state) => state.setUpdateOpen);
  const update = useUi((state) => state.update);
  const check = useMutation({
    mutationFn: async (channel: Channel) => {
      const found = await call("check_update", { channel });
      setUpdate(found);
      return Date.now() / 1000;
    },
  });

  const setChannel = (channel: Channel) => {
    void saveSettings({ channel });
    check.mutate(channel);
  };

  return (
    <>
      <div className="flex flex-col">
        <Row
          label="Version"
          actions={
            <>
              {update && (
                <Button variant="primary" size="sm" onClick={() => setUpdateOpen(true)}>
                  Update to {update.version}
                </Button>
              )}
              <Button
                size="sm"
                disabled={check.isPending}
                onClick={() => check.mutate(settings.channel)}
              >
                Check for updates
              </Button>
            </>
          }
          description={
            check.isPending ? (
              <span role="status">Checking</span>
            ) : check.isError ? (
              <span role="alert" className="text-danger">
                {errorText(reportOf(check.error))}
              </span>
            ) : update ? (
              `Version ${update.version} is ready to install`
            ) : check.data ? (
              `Up to date, checked at ${time(check.data)}`
            ) : undefined
          }
        >
          {version}
        </Row>
        <Row
          label="On start"
          actions={
            <Switch
              label="Check for updates on start"
              checked={settings.checkUpdatesOnStart}
              onCheckedChange={(checkUpdatesOnStart) => void saveSettings({ checkUpdatesOnStart })}
            />
          }
        >
          Check for updates
        </Row>
      </div>
      <Group title="Channel">
        <RadioGroup<Channel> label="Channel" value={settings.channel} onValueChange={setChannel}>
          <Radio value="stable" label="Stable" />
          <Radio value="beta" label="Beta" description="New features first. May have bugs." />
        </RadioGroup>
      </Group>
    </>
  );
}

export function LogsSection() {
  const { logFile } = useApp();

  const copyDiagnostics = () =>
    call("diagnostics")
      .then((report) => navigator.clipboard.writeText(report))
      .then(() => toast("Diagnostics copied"))
      .catch(showError);

  return (
    <div className="flex flex-col">
      <Row
        label="Log"
        actions={
          <Button size="sm" icon={FileText} onClick={() => call("open_log").catch(showError)}>
            Open log
          </Button>
        }
      >
        <Mono className="text-13 break-all text-fg">{logFile}</Mono>
      </Row>
      <Row
        label="Diagnostics"
        actions={
          <Button size="sm" icon={Copy} onClick={() => void copyDiagnostics()}>
            Copy diagnostics
          </Button>
        }
      >
        Versions, stores, folders and recent errors. No personal files.
      </Row>
      <Row
        label="Found a bug?"
        actions={
          <Button
            size="sm"
            icon={ArrowSquareOut}
            onClick={() => openUrl(ISSUES_URL).catch(showError)}
          >
            Report a bug on GitHub
          </Button>
        }
      >
        Paste the diagnostics into a new issue.
      </Row>
    </div>
  );
}

export function AboutSection() {
  const { version } = useApp();
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center gap-3.5">
        <span
          aria-hidden
          className="flex size-12 items-center justify-center rounded-lg bg-accent font-display text-30 leading-none font-bold text-on-accent"
        >
          <span className="cap">G</span>
        </span>
        <div className="flex flex-col gap-1.5">
          <span className="font-display text-24 leading-none font-bold text-fg">
            Gatecrasher {version}
          </span>
          <span className="text-14 leading-none text-fg-muted">Mod manager for XCOM 2</span>
        </div>
      </div>
      <p className="m-0 max-w-[560px] text-14 leading-[22px] text-fg-2">
        Free software under the GPLv3 licence. Built on the work of the Alternative Mod Launcher
        (AML) and the X2 Community Highlander teams.
      </p>
      <div className="flex gap-2">
        <Button icon={ArrowSquareOut} onClick={() => openUrl(REPO_URL).catch(showError)}>
          Source code on GitHub
        </Button>
        <Button variant="ghost" onClick={() => openUrl(LICENCE_URL).catch(showError)}>
          Licence
        </Button>
      </div>
    </div>
  );
}
