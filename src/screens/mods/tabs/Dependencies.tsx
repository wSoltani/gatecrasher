import { Warning } from "@phosphor-icons/react";
import { Fragment, type ReactNode } from "react";

import { useGame } from "@/app/context";
import { guarded } from "@/features/config/guard";
import { useUi } from "@/app/store";
import { Button } from "@/components/ui/button";
import { Mono, Text } from "@/components/ui/text";
import { FixButtons } from "@/features/checks/FixButtons";
import { rowProblem } from "@/lib/copy";
import { cn } from "@/lib/cn";
import type { Finding, Mod } from "@/lib/types";

import { type Related, relationsOf } from "./relations";

function Group({ label, children }: { label: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-1">
      <h3 className="m-0 text-13 leading-5 font-normal text-fg-muted">{label}</h3>
      {children}
    </section>
  );
}

function ModLink({ mod, name }: { mod: Mod | null; name: string }) {
  if (!mod) {
    return (
      <span className="min-w-0 grow truncate text-14 font-medium text-fg" data-selectable>
        {name}
      </span>
    );
  }
  return (
    <span className="min-w-0 grow truncate">
      <Button
        variant="link"
        size="sm"
        className="-ml-1.5 text-14"
        onClick={() => guarded(() => useUi.getState().reveal(mod.key))}
      >
        {name}
      </Button>
    </span>
  );
}

function State({ warn, children }: { warn?: boolean; children: string }) {
  return (
    <span
      className={cn(
        "flex shrink-0 items-center gap-1.5 text-13",
        warn ? "text-warn-fg" : "text-fg-2",
      )}
    >
      {warn && <Warning size={14} className="shrink-0" />}
      {children}
    </span>
  );
}

function RelatedRow({ related, warnWhen }: { related: Related; warnWhen: "off" | "on" }) {
  const on = related.mod?.enabled ?? false;
  const state = related.mod ? (on ? "On" : "Off") : "Not installed";
  return (
    <div className="flex min-h-8 items-center gap-2">
      <ModLink mod={related.mod} name={related.name} />
      <State warn={warnWhen === "off" ? !on : on}>{state}</State>
    </div>
  );
}

function Names({ names }: { names: string[] }) {
  return names.map((name, index) => (
    <Fragment key={name}>
      {index > 0 && (index === names.length - 1 ? " and " : ", ")}
      <Mono className="text-fg">{name}</Mono>
    </Fragment>
  ));
}

const DEPENDENCY_CHECKS: Finding["check"][] = ["highlander", "missingRequired", "incompatible"];

export function Dependencies({
  mod,
  mods,
  findings,
}: {
  mod: Mod;
  mods: Mod[];
  findings: Finding[];
}) {
  const game = useGame();
  const relations = relationsOf(mod, mods, game.edition);
  const problems = findings.filter(
    (finding) =>
      !finding.ignored &&
      DEPENDENCY_CHECKS.includes(finding.check) &&
      finding.mods.some((each) => each.key === mod.key),
  );
  const { needs, incompatible, neededBy, runAfter, runBefore, runGroup } = relations;
  const hasOrder = runAfter.length > 0 || runBefore.length > 0 || runGroup !== "standard";

  if (needs.length + incompatible.length + neededBy.length === 0 && !hasOrder) {
    return <Text tone="muted">This mod doesn’t name any mods it needs or can’t run with.</Text>;
  }

  return (
    <>
      {problems.map((finding) => (
        <div key={finding.id} className="flex flex-col gap-2.5 rounded-md bg-warn-soft p-3">
          <span className="text-14 leading-5 text-fg">{rowProblem(finding, mod)}</span>
          {finding.fixes.length > 0 && (
            <div className="flex flex-wrap gap-2">
              <FixButtons finding={finding} />
            </div>
          )}
        </div>
      ))}
      {needs.length > 0 && (
        <Group label="Needs">
          {needs.map((need) => (
            <RelatedRow key={need.dlcName} related={need} warnWhen="off" />
          ))}
        </Group>
      )}
      {incompatible.length > 0 && (
        <Group label="Can’t run with">
          {incompatible.map((other) => (
            <RelatedRow key={other.dlcName} related={other} warnWhen="on" />
          ))}
        </Group>
      )}
      {neededBy.length > 0 && (
        <Group label="Needed by">
          {neededBy.map((other) => (
            <div key={other.key} className="flex min-h-8 items-center gap-2">
              <ModLink mod={other} name={other.title} />
              <State>{other.enabled ? "On" : "Off"}</State>
            </div>
          ))}
        </Group>
      )}
      {hasOrder && (
        <Group label="Run order">
          <Text>
            {runGroup !== "standard" && `Runs in the ${runGroup} group. `}
            {runAfter.length > 0 && (
              <>
                Runs after <Names names={runAfter} />.{" "}
              </>
            )}
            {runBefore.length > 0 && (
              <>
                Runs before <Names names={runBefore} />.
              </>
            )}
          </Text>
        </Group>
      )}
    </>
  );
}
